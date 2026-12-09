<script lang="ts">
  import { formatFahrenheit, formatRetention, labTabs, type LabTab } from "./controller-lab/helpers";
  import { invoke } from "@tauri-apps/api/core";
  import type {
    Volume,
    PackagingTeardown,
    QuantumEntropyResult,
    GhostHsmResult,
    FtlStealthAnalysis,
    ArrheniusRetentionResult,
    IsppSimResult,
  } from "./types";
  import { formatBytes } from "./types";
  import WearLevelingSimulator from "./WearLevelingSimulator.svelte";
  import SiliconHeritageTimeline from "./SiliconHeritageTimeline.svelte";
  import FlashInfographic from "./FlashInfographic.svelte";

  let { volume }: { volume: Volume | null } = $props();

  let activeTab = $state<LabTab>("teardown");

  // ── 1. Teardown State ──
  let selectedFormFactor = $state<"auto" | "full" | "micro">("auto");
  let teardown = $state<PackagingTeardown | null>(null);
  let loadingTeardown = $state(false);

  // ── 2. Quantum Entropy State ──
  let entropyResult = $state<QuantumEntropyResult | null>(null);
  let samplingEntropy = $state(false);
  let entropyError = $state<string | null>(null);

  // ── 3. Ghost HSM State ──
  let hsmChallenge = $state("Tx: Send 0.25 BTC to bc1q9x... | Nonce: 849204");
  let hsmResult = $state<GhostHsmResult | null>(null);
  let signingHsm = $state(false);

  // ── 4. Chameleon Drive State ──
  let stealthAnalysis = $state<FtlStealthAnalysis | null>(null);
  let knockStep = $state<number>(0);
  let stealthUnlocked = $state<boolean>(false);

  // Load Teardown Info
  async function loadTeardown(formFactor?: "full" | "micro") {
    if (!volume) return;
    loadingTeardown = true;
    try {
      teardown = await invoke<PackagingTeardown>("get_packaging_teardown", {
        mountPoint: volume.mount_point,
        forcedFormFactor: formFactor ?? (selectedFormFactor === "auto" ? null : selectedFormFactor),
      });
    } catch (e) {
      console.error("Failed to load packaging teardown:", e);
    } finally {
      loadingTeardown = false;
    }
  }

  // Probe Quantum Entropy
  async function runEntropyHarvest() {
    if (!volume || samplingEntropy) return;
    samplingEntropy = true;
    entropyError = null;
    try {
      entropyResult = await invoke<QuantumEntropyResult>("probe_quantum_entropy", {
        mountPoint: volume.mount_point,
        sampleCount: 128,
      });
    } catch (e: any) {
      entropyError = typeof e === "string" ? e : (e.message || "Failed to harvest timing entropy");
    } finally {
      samplingEntropy = false;
    }
  }

  // Simulate Ghost HSM Challenge
  async function runHsmSigning() {
    if (signingHsm) return;
    signingHsm = true;
    try {
      hsmResult = await invoke<GhostHsmResult>("simulate_ghost_hsm_challenge", {
        challenge: hsmChallenge,
      });
    } catch (e) {
      console.error("HSM simulation failed:", e);
    } finally {
      signingHsm = false;
    }
  }

  // Load FTL Stealth Analysis
  async function loadStealthAnalysis() {
    if (!volume) return;
    try {
      stealthAnalysis = await invoke<FtlStealthAnalysis>("get_ftl_stealth_analysis", {
        advertisedBytes: volume.total_space,
      });
    } catch (e) {
      console.error("Stealth analysis failed:", e);
    }
  }

  // Chameleon Knock Sequence Simulation
  function triggerKnock(step: number) {
    if (step === 1 && knockStep === 0) {
      knockStep = 1;
    } else if (step === 2 && knockStep === 1) {
      knockStep = 2;
    } else if (step === 3 && knockStep === 2) {
      knockStep = 3;
      stealthUnlocked = true;
    } else {
      knockStep = 0;
      stealthUnlocked = false;
    }
  }

  function resetKnock() {
    knockStep = 0;
    stealthUnlocked = false;
  }

  // ── 5. Arrhenius Quantum Retention State ──
  let arrheniusTemp = $state(25);
  let arrheniusPeCycles = $state(150);
  let arrheniusRatedPe = $state(3000);
  let arrheniusResult = $state<ArrheniusRetentionResult | null>(null);

  async function calculateArrhenius(temp = arrheniusTemp, pe = arrheniusPeCycles, rated = arrheniusRatedPe) {
    try {
      arrheniusResult = await invoke<ArrheniusRetentionResult>("calculate_arrhenius_retention", {
        ambientTempCelsius: temp,
        peCycles: pe,
        ratedPe: rated,
      });
    } catch (e) {
      console.error("Failed to calculate Arrhenius retention:", e);
    }
  }

  // ── 6. ISPP State ──
  let isppCondition = $state<"pristine" | "moderate" | "fatigued">("fatigued");
  let isppResult = $state<IsppSimResult | null>(null);

  async function runIsppSim(cond = isppCondition) {
    try {
      isppResult = await invoke<IsppSimResult>("simulate_ispp_pulse_train", {
        cellCondition: cond,
      });
    } catch (e) {
      console.error("Failed to simulate ISPP pulse train:", e);
    }
  }

  $effect(() => {
    if (volume) {
      loadTeardown();
      loadStealthAnalysis();
      calculateArrhenius();
      runIsppSim();
      // Auto-run initial simulations
      if (!hsmResult) runHsmSigning();
      if (!entropyResult) runEntropyHarvest();
    }
  });
</script>

<div class="controller-lab-card">
  <!-- Header Bar -->
  <div class="lab-header">
    <div class="lab-title-group">
      <div class="lab-chip">ARM CONTROLLER LAB</div>
      <h3 class="lab-title">Silicon Microcontroller Studio & Teardown</h3>
      <p class="lab-subtitle">
        Investigating the autonomous 32-bit computer embedded inside your flash card
      </p>
    </div>

    <!-- Mode Selector Tabs -->
    <div class="lab-nav">
      {#each labTabs as tab (tab.id)}
        <button
          type="button"
          class="lab-nav-btn {activeTab === tab.id ? 'active' : ''}"
          aria-pressed={activeTab === tab.id}
          onclick={() => activeTab = tab.id}
        >
          {tab.label}
        </button>
      {/each}
    </div>
  </div>

  <!-- TAB 1: ANATOMICAL TEARDOWN (Full-Size SD vs MicroSD Monolith) -->
  {#if activeTab === "teardown"}
    <div class="lab-content animate-fade">
      <div class="form-factor-toggle-bar">
        <span class="toggle-label">Form Factor Architecture:</span>
        <div class="btn-group">
          <button
            type="button"
            aria-pressed={selectedFormFactor === 'full'}
            class="toggle-btn {selectedFormFactor === 'full' ? 'active' : ''}"
            onclick={() => { selectedFormFactor = 'full'; loadTeardown('full'); }}
          >
            Full-Size SD (Discrete PCB)
          </button>
          <button
            type="button"
            aria-pressed={selectedFormFactor === 'micro'}
            class="toggle-btn {selectedFormFactor === 'micro' ? 'active' : ''}"
            onclick={() => { selectedFormFactor = 'micro'; loadTeardown('micro'); }}
          >
            MicroSD (Monolithic SiP)
          </button>
        </div>
      </div>

      {#if teardown}
        <div class="teardown-grid">
          <!-- Left: Architectural Diagram Card -->
          <div class="blueprint-card">
            <div class="blueprint-header">
              <span class="badge-tech">{teardown.is_monolith ? "SYSTEM-IN-PACKAGE (SiP)" : "DISCRETE MULTI-CHIP"}</span>
              <span class="blueprint-dims">{teardown.dimensions_mm}</span>
            </div>

            <div class="blueprint-stage">
              {#if teardown.is_monolith}
                <!-- MicroSD Monolith Cutaway -->
                <div class="monolith-stack">
                  <div class="layer layer-epoxy">
                    <span class="layer-tag">Black Molded Epoxy Resin Block (1.0mm)</span>
                  </div>
                  <div class="layer layer-wirebonds">
                    <span class="layer-tag">15µm Microscopic Gold Wire Bonds</span>
                  </div>
                  <div class="layer layer-stacked-dies">
                    <div class="sub-die controller-die">ARM Controller Die (30µm)</div>
                    <div class="sub-die nand-die">3D NAND Die #1 (30µm)</div>
                    <div class="sub-die nand-die">3D NAND Die #2 (30µm)</div>
                  </div>
                  <div class="layer layer-pads">
                    <span class="layer-tag">Buried Substrate Test Pads</span>
                  </div>
                </div>
              {:else}
                <!-- Full-Size SD Discrete PCB Cutaway -->
                <div class="discrete-assembly">
                  <div class="clamshell-outer">
                    <div class="top-housing">Top Plastic Ultrasonic-Welded Shell</div>
                    <div class="pcb-core">
                      <div class="chip controller-chip">
                        <div class="chip-label">ARM / 8051</div>
                        <div class="chip-sub">Controller IC</div>
                      </div>
                      <div class="chip nand-package">
                        <div class="chip-label">NAND Flash</div>
                        <div class="chip-sub">Multi-Die Package</div>
                      </div>
                      <div class="test-pads-group">
                        <span class="pad"></span><span class="pad"></span><span class="pad"></span>
                        <span class="pad-label">JTAG / Factory Test Pads</span>
                      </div>
                    </div>
                    <div class="slider-notch-demo">
                      <span class="slider-icon">🔒</span>
                      <span class="slider-text">Mechanical Write-Protect Notch (Passive Plastic)</span>
                    </div>
                  </div>
                </div>
              {/if}
            </div>

            <div class="teardown-verdict">
              <p class="teardown-text">{teardown.teardown_notes}</p>
            </div>
          </div>

          <!-- Right: Silicon Physics & Engineering Comparison -->
          <div class="teardown-specs-card">
            <h4 class="card-subtitle">Mechanical & Silicon Specifications</h4>

            <div class="spec-row">
              <span class="spec-name">Surface Area</span>
              <span class="spec-val highlight">{teardown.surface_area_mm2} mm²</span>
            </div>
            <div class="spec-row">
              <span class="spec-name">Thermal Dissipation</span>
              <span class="spec-val">{teardown.thermal_dissipation_factor}</span>
            </div>
            <div class="spec-row">
              <span class="spec-name">Decapping Difficulty</span>
              <span class="spec-val {teardown.is_monolith ? 'danger-text' : ''}">{teardown.decapping_difficulty}</span>
            </div>
            <div class="spec-row">
              <span class="spec-name">Write Protection</span>
              <span class="spec-val">{teardown.write_protect_mechanism}</span>
            </div>
            <div class="spec-row">
              <span class="spec-name">Physical Pin Count</span>
              <span class="spec-val">{teardown.pin_count} Pins ({teardown.bus_topology})</span>
            </div>

            <!-- Fun Fact Banner -->
            <div class="fun-fact-box">
              <div class="fact-icon">💡</div>
              <div class="fact-content">
                <strong>The Write-Protect Switch Myth:</strong>
                {#if teardown.is_monolith}
                  MicroSD cards have no physical lock switch. Any write-protection is strictly logical via the CSD register bits <code>TMP_WRITE_PROTECT</code> or <code>PERM_WRITE_PROTECT</code>.
                {:else}
                  The plastic slider switch on a full-size SD card has <strong>zero electrical connection to the silicon</strong>! It is a purely passive piece of plastic that nudges an optical or leaf-spring sensor inside the computer's card reader slot.
                {/if}
              </div>
            </div>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  <!-- TAB 2: 6 CREATIVE ARCHETYPES -->
  {#if activeTab === "archetypes"}
    <div class="lab-content animate-fade">
      <div class="archetypes-grid">
        <!-- 1: Ghost HSM -->
        <button type="button" class="archetype-card" onclick={() => activeTab = 'hsm'}>
          <div class="arch-top">
            <span class="arch-emoji">🔐</span>
            <span class="arch-tag">CRYPTO ENCLAVE</span>
          </div>
          <h4 class="arch-title">1. Ghost Hardware Security Module (HSM)</h4>
          <p class="arch-desc">
            Turns the card into a physical Bitcoin cold wallet or SSH hardware signer. The private key is burned into the ARM chip's 64KB SRAM and never touches host RAM.
          </p>
          <span class="arch-action">Launch Interactive Demo →</span>
        </button>

        <!-- 2: Chameleon Drive -->
        <button type="button" class="archetype-card" onclick={() => activeTab = 'chameleon'}>
          <div class="arch-top">
            <span class="arch-emoji">🦎</span>
            <span class="arch-tag">STEALTH FTL</span>
          </div>
          <h4 class="arch-title">2. The Chameleon "Knock-Code" Drive</h4>
          <p class="arch-desc">
            The ARM chip maintains dual FTL lookup tables. Default reads show harmless camera photos; a secret sequence of rapid LBA reads unlocks a hidden encrypted operating system.
          </p>
          <span class="arch-action">Test FTL Knock Sequence →</span>
        </button>

        <!-- 3: TOCTOU Injector -->
        <div class="archetype-card static">
          <div class="arch-top">
            <span class="arch-emoji">🎯</span>
            <span class="arch-tag">BUNNIE HUANG 30C3</span>
          </div>
          <h4 class="arch-title">3. TOCTOU In-Flight Payload Injector</h4>
          <p class="arch-desc">
            Time-Of-Check to Time-Of-Use: On the first OS read (signature verification), the controller serves clean bytes. On the second read (execution), it swaps the buffer with exploit code in-flight.
          </p>
          <div class="defense-badge">✓ Neutralized by macOS FileVault & SIP</div>
        </div>

        <!-- 4: Quantum Entropy -->
        <button type="button" class="archetype-card" onclick={() => activeTab = 'entropy'}>
          <div class="arch-top">
            <span class="arch-emoji">⚡</span>
            <span class="arch-tag">HARDWARE TRNG</span>
          </div>
          <h4 class="arch-title">4. Physical Quantum & RTN Entropy</h4>
          <p class="arch-desc">
            Harvests random electron tunneling and Random Telegraph Noise (RTN) from raw NAND cells to generate cryptographically unbiased true random numbers at hardware speeds.
          </p>
          <span class="arch-action">Harvest Live Jitter →</span>
        </button>

        <!-- 5: Silicon Zeroization -->
        <div class="archetype-card">
          <div class="arch-top">
            <span class="arch-emoji">💥</span>
            <span class="arch-tag">ANTI-FORENSICS</span>
          </div>
          <h4 class="arch-title">5. Silicon Zeroization / Dead-Man's Switch</h4>
          <p class="arch-desc">
            Instead of standard multi-hour OS file overwrites, the ARM controller commands on-die charge pumps to fire simultaneous 20V erase pulses across all blocks, sanitizing the die in &lt;200ms.
          </p>
          <div class="spec-note">&lt;200ms Full Hardware Sanitization</div>
        </div>

        <!-- 6: Autonomous Micro-Server -->
        <div class="archetype-card">
          <div class="arch-top">
            <span class="arch-emoji">📡</span>
            <span class="arch-tag">RETRO HARDWARE</span>
          </div>
          <h4 class="arch-title">6. Autonomous Micro-Server (Eye-Fi Era)</h4>
          <p class="arch-desc">
            Pioneered by Eye-Fi & Transcend: Cramming an entire ARM9 SoC, 32MB RAM, Linux 2.6 kernel, BusyBox, Web server, and 802.11 Wi-Fi radio directly inside an SD card clamshell.
          </p>
          <div class="spec-note">Embedded Linux inside SD Casing</div>
        </div>
      </div>
    </div>
  {/if}

  <!-- TAB 3: QUANTUM TRNG HARVESTER -->
  {#if activeTab === "entropy"}
    <div class="lab-content animate-fade">
      <div class="feature-pane">
        <div class="pane-header">
          <div>
            <h4 class="pane-title">Quantum Tunneling & RTN Timing Jitter Harvester</h4>
            <p class="pane-subtitle">Extracting physical entropy from nanosecond read variance across flash memory cells</p>
          </div>
          <button
            type="button"
            class="btn-action"
            onclick={runEntropyHarvest}
            disabled={samplingEntropy}
          >
            {samplingEntropy ? "Sampling Nanoseconds..." : "⚡ Sample Fresh Entropy"}
          </button>
        </div>

        {#if entropyResult}
          <div class="entropy-metrics-grid">
            <div class="metric-card">
              <span class="m-label">Shannon Entropy</span>
              <span class="m-val cyan">{entropyResult.shannon_entropy_bits} <span class="m-unit">bits/byte</span></span>
              <span class="m-sub">Max theoretical: 8.00 bits</span>
            </div>
            <div class="metric-card">
              <span class="m-label">Min-Entropy</span>
              <span class="m-val">{entropyResult.min_entropy_bits} <span class="m-unit">bits/byte</span></span>
              <span class="m-sub">Worst-case predictability</span>
            </div>
            <div class="metric-card">
              <span class="m-label">Timing Jitter Variance</span>
              <span class="m-val amber">{entropyResult.jitter_variance_ns} <span class="m-unit">ns</span></span>
              <span class="m-sub">Silicon physical fluctuation</span>
            </div>
            <div class="metric-card">
              <span class="m-label">Entropy Quality</span>
              <span class="m-val emerald">{entropyResult.entropy_quality}</span>
              <span class="m-sub">{entropyResult.samples_count} micro-burst samples</span>
            </div>
          </div>

          <div class="bitstream-box">
            <div class="bitstream-header">
              <span>Extracted Hardware True Random Bitstream (Sample Hex):</span>
              <span class="source-tag">{entropyResult.physical_source}</span>
            </div>
            <code class="bitstream-code">{entropyResult.bitstream_hex}</code>
          </div>

          <p class="explanation-p">{entropyResult.explanation}</p>
        {:else if entropyError}
          <div class="error-banner" role="alert">{entropyError}</div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- TAB 4: GHOST HSM SIMULATION -->
  {#if activeTab === "hsm"}
    <div class="lab-content animate-fade">
      <div class="feature-pane">
        <div class="pane-header">
          <div>
            <h4 class="pane-title">Ghost Hardware Security Module (HSM) Simulation</h4>
            <p class="pane-subtitle">Air-gapped transaction signing via controller-isolated memory enclave</p>
          </div>
          <button
            type="button"
            class="btn-action"
            onclick={runHsmSigning}
            disabled={signingHsm}
          >
            {signingHsm ? "Signing in Controller..." : "🔐 Sign Challenge Payload"}
          </button>
        </div>

        <div class="challenge-input-box">
          <label for="challenge-input" class="input-label">Host Challenge Payload (Simulated Tx or SSH Challenge):</label>
          <input
            id="challenge-input"
            type="text"
            class="challenge-input"
            bind:value={hsmChallenge}
            placeholder="Enter challenge payload to sign..."
          />
        </div>

        {#if hsmResult}
          <div class="hsm-results-card">
            <div class="hsm-row">
              <span class="h-name">Enclave Architecture</span>
              <span class="h-val emerald">{hsmResult.isolated_core}</span>
            </div>
            <div class="hsm-row">
              <span class="h-name">Public Key Fingerprint</span>
              <span class="h-val cyan font-mono">{hsmResult.public_key_fingerprint}</span>
            </div>
            <div class="hsm-row">
              <span class="h-name">Host RAM Footprint</span>
              <span class="h-val emerald highlight">{hsmResult.host_ram_exposure}</span>
            </div>
            <div class="hsm-row">
              <span class="h-name">Generated Signature</span>
              <span class="h-val font-mono sig-text">{hsmResult.signature_hex}</span>
            </div>
            <div class="hsm-row">
              <span class="h-name">Enclave Signing Latency</span>
              <span class="h-val">{hsmResult.execution_time_us} µs</span>
            </div>

            <div class="hsm-verdict-box">
              <span class="verdict-icon">🛡️</span>
              <span class="verdict-text">{hsmResult.security_verdict}</span>
            </div>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- TAB 5: CHAMELEON DRIVE FTL STEALTH -->
  {#if activeTab === "chameleon"}
    <div class="lab-content animate-fade">
      <div class="feature-pane">
        <div class="pane-header">
          <div>
            <h4 class="pane-title">Chameleon Drive: Dual-FTL Stealth Simulation</h4>
            <p class="pane-subtitle">Hiding sovereign partitions inside controller over-provisioning reserve blocks</p>
          </div>
          <button type="button" class="btn-action-ghost" onclick={resetKnock}>
            ↺ Reset Knock State
          </button>
        </div>

        {#if stealthAnalysis}
          <div class="stealth-metrics-row">
            <div class="s-metric">
              <span class="s-label">Advertised Capacity</span>
              <span class="s-val">{formatBytes(stealthAnalysis.total_advertised_lba_bytes)}</span>
            </div>
            <div class="s-metric">
              <span class="s-label">Estimated Silicon Dies</span>
              <span class="s-val">{formatBytes(stealthAnalysis.estimated_raw_nand_bytes)}</span>
            </div>
            <div class="s-metric">
              <span class="s-label">Controller Reserve Gap</span>
              <span class="s-val emerald">{formatBytes(stealthAnalysis.controller_reserve_bytes)} ({stealthAnalysis.over_provisioning_percent}%)</span>
            </div>
            <div class="s-metric">
              <span class="s-label">Max Stealth Vault Capacity</span>
              <span class="s-val cyan">{formatBytes(stealthAnalysis.stealth_vault_capacity_estimate)}</span>
            </div>
          </div>

          <!-- Interactive Knock-Code Simulator -->
          <div class="knock-simulator-card">
            <h5 class="knock-title">Interactive LBA Knock Sequence Simulator</h5>
            <p class="knock-sub">Click the steps in exact sequence to simulate the ARM controller switching FTL pointers:</p>

            <div class="knock-steps-bar">
              <button
                type="button"
                class="knock-step-btn {knockStep >= 1 ? 'completed' : ''}"
                onclick={() => triggerKnock(1)}
              >
                1. Read Sector 4096 {knockStep >= 1 ? "✓" : ""}
              </button>
              <button
                type="button"
                class="knock-step-btn {knockStep >= 2 ? 'completed' : ''}"
                onclick={() => triggerKnock(2)}
              >
                2. Write 1 Byte to 8192 {knockStep >= 2 ? "✓" : ""}
              </button>
              <button
                type="button"
                class="knock-step-btn {knockStep >= 3 ? 'completed' : ''}"
                onclick={() => triggerKnock(3)}
              >
                3. Read Sector 12345 {knockStep >= 3 ? "✓" : ""}
              </button>
            </div>

            <!-- FTL Pointer Status Display -->
            <div class="ftl-state-display {stealthUnlocked ? 'unlocked' : 'decoy'}">
              <div class="ftl-status-icon">{stealthUnlocked ? "🔓" : "📷"}</div>
              <div class="ftl-status-body">
                <div class="ftl-title">
                  ACTIVE FTL POINTER: <strong>{stealthUnlocked ? "SOVEREIGN STEALTH VAULT" : "PUBLIC DECOY PARTITION"}</strong>
                </div>
                <div class="ftl-detail">
                  {stealthUnlocked
                    ? "FTL mapping table swapped in controller SRAM. Raw hidden blocks exposed to host OS."
                    : "Standard LBA mapping active. Host sees innocuous media files. Zero evidence of hidden volume."}
                </div>
              </div>
            </div>
          </div>

          <p class="explanation-p">{stealthAnalysis.technical_breakdown}</p>
        {/if}
      </div>
    </div>
  {/if}

  <!-- TAB 6: WEAR-LEVELING SIMULATOR -->
  {#if activeTab === "wear_leveling"}
    <div class="lab-content animate-fade">
      <WearLevelingSimulator />
    </div>
  {/if}

  <!-- TAB 7: SILICON HERITAGE (30-YEAR CHRONICLE) -->
  {#if activeTab === "heritage"}
    <div class="lab-content animate-fade">
      <SiliconHeritageTimeline />
    </div>
  {/if}

  <!-- TAB 8: ARRHENIUS QUANTUM THERMODYNAMIC DECAY -->
  {#if activeTab === "arrhenius"}
    <div class="lab-content animate-fade">
      <div class="feature-pane">
        <div class="pane-header">
          <div>
            <h4 class="pane-title">Arrhenius Thermodynamic Retention Calculator</h4>
            <p class="pane-subtitle">Calculating exponential charge loss vs. temperature using solid-state activation physics</p>
          </div>
        </div>

        <div class="arrhenius-controls-grid">
          <div class="ctrl-slider-group">
            <div class="ctrl-slider-header">
              <span class="ctrl-slider-label">Storage Ambient Temperature</span>
              <span class="ctrl-slider-val">{arrheniusTemp}°C ({formatFahrenheit(arrheniusTemp)}°F)</span>
            </div>
            <input
              type="range"
              aria-label="Storage Ambient Temperature"
              min="10"
              max="70"
              bind:value={arrheniusTemp}
              oninput={() => calculateArrhenius(arrheniusTemp, arrheniusPeCycles, arrheniusRatedPe)}
              class="custom-range"
            />
            <div class="slider-ticks">
              <span>10°C (Cold Storage)</span>
              <span>25°C (Room)</span>
              <span>45°C (Warm Shelf)</span>
              <span>65°C (Hot Car)</span>
            </div>
          </div>

          <div class="ctrl-slider-group">
            <div class="ctrl-slider-header">
              <span class="ctrl-slider-label">Current P/E Cycle Stress</span>
              <span class="ctrl-slider-val">{arrheniusPeCycles} / {arrheniusRatedPe} Cycles</span>
            </div>
            <input
              type="range"
              aria-label="Current P/E Cycle Stress"
              min="0"
              max="3000"
              step="50"
              bind:value={arrheniusPeCycles}
              oninput={() => calculateArrhenius(arrheniusTemp, arrheniusPeCycles, arrheniusRatedPe)}
              class="custom-range"
            />
            <div class="slider-ticks">
              <span>0 (Pristine)</span>
              <span>1,000 (Medium)</span>
              <span>2,000 (Worn)</span>
              <span>3,000 (Fatigued)</span>
            </div>
          </div>
        </div>

        {#if arrheniusResult}
          <div class="arrhenius-metrics-row">
            <div class="a-metric">
              <span class="a-label">ESTIMATED DATA RETENTION</span>
              <span class="a-val accent">
                {formatRetention(arrheniusResult)}
              </span>
              <span class="a-sub">Before unpowered quantum bit flip</span>
            </div>
            <div class="a-metric">
              <span class="a-label">THERMAL ACCELERATION FACTOR</span>
              <span class="a-val warning">{arrheniusResult.acceleration_factor.toFixed(1)}×</span>
              <span class="a-sub">vs standard 25°C baseline</span>
            </div>
            <div class="a-metric">
              <span class="a-label">ACTIVATION ENERGY (Ea)</span>
              <span class="a-val">{arrheniusResult.activation_energy_ev} eV</span>
              <span class="a-sub">SiO₂ dielectric potential barrier</span>
            </div>
          </div>

          <div class="recommendation-box" class:alert={arrheniusTemp > 45}>
            <span class="rec-icon">{arrheniusTemp > 45 ? "🚨" : "🛡️"}</span>
            <div class="rec-body">
              <strong class="rec-title">{arrheniusResult.recommendation}</strong>
              <p class="rec-p">{arrheniusResult.physics_explanation}</p>
            </div>
          </div>
        {/if}

        <FlashInfographic type="arrhenius_retention" />
      </div>
    </div>
  {/if}

  <!-- TAB 9: ISPP PULSE-TRAIN JITTER SIMULATOR -->
  {#if activeTab === "ispp"}
    <div class="lab-content animate-fade">
      <div class="feature-pane">
        <div class="pane-header">
          <div>
            <h4 class="pane-title">Incremental Step Pulse Programming (ISPP) Simulator</h4>
            <p class="pane-subtitle">Live program-verify loop execution demonstrating the atomic origin of tail latency jitter</p>
          </div>
          <div class="condition-btn-group">
            <button
              type="button"
              aria-pressed={isppCondition === 'pristine'}
              class="btn-toggle {isppCondition === 'pristine' ? 'active' : ''}"
              onclick={() => { isppCondition = 'pristine'; runIsppSim('pristine'); }}
            >
              Pristine (0 P/E)
            </button>
            <button
              type="button"
              aria-pressed={isppCondition === 'moderate'}
              class="btn-toggle {isppCondition === 'moderate' ? 'active' : ''}"
              onclick={() => { isppCondition = 'moderate'; runIsppSim('moderate'); }}
            >
              Moderate (1,000 P/E)
            </button>
            <button
              type="button"
              aria-pressed={isppCondition === 'fatigued'}
              class="btn-toggle {isppCondition === 'fatigued' ? 'active' : ''}"
              onclick={() => { isppCondition = 'fatigued'; runIsppSim('fatigued'); }}
            >
              Fatigued (3,000+ P/E)
            </button>
          </div>
        </div>

        {#if isppResult}
          <div class="ispp-summary-row">
            <div class="ispp-metric">
              <span class="ispp-label">Total Pulses Required</span>
              <span class="ispp-val {isppResult.total_pulses_needed > 5 ? 'warning' : 'success'}">
                {isppResult.total_pulses_needed} Pulses
              </span>
              <span class="ispp-sub">Step-and-verify loops</span>
            </div>
            <div class="ispp-metric">
              <span class="ispp-label">Program Time</span>
              <span class="ispp-val">{isppResult.total_programming_time_us.toFixed(0)} µs</span>
              <span class="ispp-sub">Total tunneling exposure</span>
            </div>
            <div class="ispp-metric">
              <span class="ispp-label">Latency Inflation Factor</span>
              <span class="ispp-val {isppResult.latency_inflation_factor > 2 ? 'danger' : 'normal'}">
                {isppResult.latency_inflation_factor}×
              </span>
              <span class="ispp-sub">vs pristine cell speed</span>
            </div>
          </div>

          <!-- Pulse Train Visualizer -->
          <div class="pulse-train-bar">
            {#each isppResult.pulses as pulse}
              <div class="pulse-column" class:last={pulse.passed_verification}>
                <span class="pulse-v">{pulse.voltage_volts}V</span>
                <div
                  class="pulse-bar"
                  style="height: {(pulse.voltage_volts - 14) * 22}px; background: {pulse.passed_verification ? '#22c55e' : 'rgba(56, 189, 248, 0.75)'};"
                ></div>
                <span class="pulse-step">#{pulse.step_number}</span>
                <span class="pulse-status">{pulse.passed_verification ? "PASS" : "RETRY"}</span>
              </div>
            {/each}
          </div>

          <div class="ispp-verdict-box">
            <p>{isppResult.scientific_verdict}</p>
          </div>
        {/if}

        <FlashInfographic type="ispp_pulses" />
      </div>
    </div>
  {/if}
</div>

<style lang="postcss">
  @import "./controller-lab/controllerLab.css";
</style>
