<script lang="ts">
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

  type LabTab = "teardown" | "archetypes" | "wear_leveling" | "heritage" | "entropy" | "hsm" | "chameleon" | "arrhenius" | "ispp";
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
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'teardown' ? 'active' : ''}"
        onclick={() => activeTab = 'teardown'}
      >
        🔬 Anatomical Teardown
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'archetypes' ? 'active' : ''}"
        onclick={() => activeTab = 'archetypes'}
      >
        🛡️ 6 Creative Archetypes
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'wear_leveling' ? 'active' : ''}"
        onclick={() => activeTab = 'wear_leveling'}
      >
        🔄 Wear-Leveling Matrix
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'heritage' ? 'active' : ''}"
        onclick={() => activeTab = 'heritage'}
      >
        📜 Silicon Heritage (30yr)
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'arrhenius' ? 'active' : ''}"
        onclick={() => activeTab = 'arrhenius'}
      >
        ⏳ Arrhenius Decay
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'ispp' ? 'active' : ''}"
        onclick={() => activeTab = 'ispp'}
      >
        📈 ISPP Jitter
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'entropy' ? 'active' : ''}"
        onclick={() => activeTab = 'entropy'}
      >
        ⚡ Quantum TRNG
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'hsm' ? 'active' : ''}"
        onclick={() => activeTab = 'hsm'}
      >
        🔐 Ghost HSM
      </button>
      <button
        type="button"
        class="lab-nav-btn {activeTab === 'chameleon' ? 'active' : ''}"
        onclick={() => activeTab = 'chameleon'}
      >
        🦎 Chameleon Drive
      </button>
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
            class="toggle-btn {selectedFormFactor === 'full' ? 'active' : ''}"
            onclick={() => { selectedFormFactor = 'full'; loadTeardown('full'); }}
          >
            Full-Size SD (Discrete PCB)
          </button>
          <button
            type="button"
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
          <div class="error-banner">{entropyError}</div>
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
              <span class="ctrl-slider-val">{arrheniusTemp}°C ({(arrheniusTemp * 9/5 + 32).toFixed(0)}°F)</span>
            </div>
            <input
              type="range"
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
                {arrheniusResult.estimated_retention_years >= 1
                  ? arrheniusResult.estimated_retention_years.toFixed(1) + " Years"
                  : arrheniusResult.estimated_retention_days.toFixed(0) + " Days"}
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
              class="btn-toggle {isppCondition === 'pristine' ? 'active' : ''}"
              onclick={() => { isppCondition = 'pristine'; runIsppSim('pristine'); }}
            >
              Pristine (0 P/E)
            </button>
            <button
              type="button"
              class="btn-toggle {isppCondition === 'moderate' ? 'active' : ''}"
              onclick={() => { isppCondition = 'moderate'; runIsppSim('moderate'); }}
            >
              Moderate (1,000 P/E)
            </button>
            <button
              type="button"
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

<style>
  .controller-lab-card {
    background: rgba(15, 20, 32, 0.85);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid rgba(99, 102, 241, 0.25);
    border-radius: 16px;
    padding: 24px;
    margin-top: 24px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.4), inset 0 1px 0 rgba(255, 255, 255, 0.08);
  }

  .lab-header {
    display: flex;
    flex-direction: column;
    gap: 16px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding-bottom: 18px;
    margin-bottom: 20px;
  }

  .lab-chip {
    display: inline-block;
    padding: 2px 8px;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    background: rgba(245, 158, 11, 0.18);
    color: #f59e0b;
    border: 1px solid rgba(245, 158, 11, 0.4);
    border-radius: 6px;
    margin-bottom: 6px;
  }

  .lab-title {
    margin: 0;
    font-size: 18px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .lab-subtitle {
    margin: 4px 0 0;
    font-size: 13px;
    color: var(--flashpulse-text-muted);
  }

  .lab-nav {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .lab-nav-btn {
    padding: 7px 14px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #94a3b8;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    font-family: inherit;
  }

  .lab-nav-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #ffffff;
    border-color: rgba(99, 102, 241, 0.4);
  }

  .lab-nav-btn.active {
    background: rgba(99, 102, 241, 0.25);
    border-color: rgba(99, 102, 241, 0.7);
    color: #ffffff;
    box-shadow: 0 0 16px rgba(99, 102, 241, 0.25);
  }

  .animate-fade {
    animation: fadeIn 0.2s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; transform: translateY(4px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* Form Factor Bar */
  .form-factor-toggle-bar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 18px;
  }

  .toggle-label {
    font-size: 13px;
    color: #94a3b8;
    font-weight: 500;
  }

  .btn-group {
    display: flex;
    gap: 6px;
  }

  .toggle-btn {
    padding: 5px 12px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
    color: #cbd5e1;
    border-radius: 6px;
    font-size: 12px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .toggle-btn.active {
    background: rgba(6, 182, 212, 0.2);
    border-color: #06b6d4;
    color: #22d3ee;
    font-weight: 600;
  }

  /* Teardown Layout */
  .teardown-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
  }

  @media (max-width: 900px) {
    .teardown-grid {
      grid-template-columns: 1fr;
    }
  }

  .blueprint-card, .teardown-specs-card {
    background: rgba(20, 26, 42, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 18px;
  }

  .blueprint-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
  }

  .badge-tech {
    font-size: 10px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 4px;
    background: rgba(99, 102, 241, 0.2);
    color: #818cf8;
    border: 1px solid rgba(99, 102, 241, 0.4);
  }

  .blueprint-dims {
    font-size: 12px;
    color: #94a3b8;
    font-family: monospace;
  }

  .blueprint-stage {
    min-height: 180px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: radial-gradient(circle at center, rgba(30, 41, 59, 0.5), rgba(15, 23, 42, 0.8));
    border-radius: 8px;
    border: 1px dashed rgba(255, 255, 255, 0.12);
    padding: 20px;
    margin-bottom: 14px;
  }

  /* Monolith Visual */
  .monolith-stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    max-width: 320px;
  }

  .layer {
    padding: 8px 12px;
    border-radius: 6px;
    text-align: center;
    font-size: 11px;
    font-weight: 600;
  }

  .layer-epoxy {
    background: #0f172a;
    border: 1.5px solid #334155;
    color: #94a3b8;
  }

  .layer-wirebonds {
    background: rgba(245, 158, 11, 0.15);
    border: 1px dashed #f59e0b;
    color: #fcd34d;
  }

  .layer-stacked-dies {
    display: flex;
    gap: 6px;
  }

  .sub-die {
    flex: 1;
    padding: 10px 4px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 700;
    text-align: center;
  }

  .controller-die {
    background: rgba(99, 102, 241, 0.25);
    border: 1px solid #6366f1;
    color: #a5b4fc;
  }

  .nand-die {
    background: rgba(6, 182, 212, 0.2);
    border: 1px solid #06b6d4;
    color: #67e8f9;
  }

  .layer-pads {
    background: rgba(30, 41, 59, 0.6);
    border: 1px dotted #64748b;
    color: #64748b;
  }

  /* Discrete Visual */
  .discrete-assembly {
    width: 100%;
    max-width: 320px;
  }

  .clamshell-outer {
    border: 1.5px solid #475569;
    border-radius: 8px;
    padding: 10px;
    background: rgba(15, 23, 42, 0.9);
  }

  .top-housing {
    font-size: 11px;
    color: #64748b;
    text-align: center;
    margin-bottom: 8px;
  }

  .pcb-core {
    background: #064e3b;
    border: 1px solid #059669;
    border-radius: 6px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .chip {
    padding: 8px;
    border-radius: 4px;
    text-align: center;
  }

  .controller-chip {
    background: #1e1b4b;
    border: 1px solid #6366f1;
  }

  .nand-package {
    background: #164e63;
    border: 1px solid #06b6d4;
  }

  .chip-label { font-size: 12px; font-weight: 700; color: #ffffff; }
  .chip-sub { font-size: 10px; color: #cbd5e1; }

  .test-pads-group {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10px;
    color: #f59e0b;
    margin-top: 4px;
  }

  .pad {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #f59e0b;
  }

  .slider-notch-demo {
    margin-top: 8px;
    font-size: 10px;
    color: #e2e8f0;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .teardown-text {
    font-size: 12px;
    color: #cbd5e1;
    line-height: 1.5;
    margin: 0;
  }

  .card-subtitle {
    margin: 0 0 14px;
    font-size: 14px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .spec-row {
    display: flex;
    justify-content: space-between;
    padding: 8px 0;
    border-bottom: 1px solid rgba(255, 255, 255, 0.05);
    font-size: 12px;
    gap: 16px;
  }

  .spec-name { color: #94a3b8; }
  .spec-val { color: #f1f5f9; text-align: right; font-weight: 500; }
  .spec-val.highlight { color: #22d3ee; font-weight: 700; font-family: monospace; }
  .spec-val.danger-text { color: #f87171; }

  .fun-fact-box {
    margin-top: 18px;
    padding: 12px;
    background: rgba(99, 102, 241, 0.12);
    border: 1px solid rgba(99, 102, 241, 0.3);
    border-radius: 8px;
    display: flex;
    gap: 10px;
    font-size: 12px;
    line-height: 1.45;
    color: #cbd5e1;
  }

  .fact-icon { font-size: 16px; flex-shrink: 0; }

  /* Archetypes Grid */
  .archetypes-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 16px;
  }

  .archetype-card {
    background: rgba(20, 26, 42, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 16px;
    cursor: pointer;
    transition: all 0.15s ease;
    text-align: left;
    font-family: inherit;
    color: inherit;
    width: 100%;
    display: flex;
    flex-direction: column;
  }

  .archetype-card.static {
    cursor: default;
  }

  .archetype-card.static:hover {
    border-color: rgba(255, 255, 255, 0.08);
    transform: none;
    box-shadow: none;
  }

  .archetype-card:hover {
    border-color: rgba(99, 102, 241, 0.5);
    transform: translateY(-2px);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
  }

  .arch-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 10px;
  }

  .arch-emoji { font-size: 20px; }
  .arch-tag {
    font-size: 9px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(99, 102, 241, 0.2);
    color: #818cf8;
  }

  .arch-title {
    margin: 0 0 8px;
    font-size: 14px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .arch-desc {
    font-size: 12px;
    color: #94a3b8;
    line-height: 1.45;
    margin: 0 0 12px;
  }

  .arch-action {
    font-size: 11px;
    font-weight: 600;
    color: #22d3ee;
  }

  .defense-badge {
    font-size: 10px;
    font-weight: 600;
    color: #34d399;
  }

  .spec-note {
    font-size: 10px;
    font-weight: 600;
    color: #a5b4fc;
  }

  /* Common Feature Pane */
  .feature-pane {
    background: rgba(20, 26, 42, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 12px;
    padding: 20px;
  }

  .pane-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 16px;
    margin-bottom: 18px;
  }

  .pane-title { margin: 0; font-size: 16px; font-weight: 700; color: #f1f5f9; }
  .pane-subtitle { margin: 4px 0 0; font-size: 12px; color: #94a3b8; }

  .btn-action {
    padding: 8px 16px;
    background: linear-gradient(135deg, #6366f1, #4f46e5);
    border: none;
    color: #ffffff;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition: all 0.15s ease;
  }

  .btn-action:hover:not(:disabled) {
    box-shadow: 0 0 16px rgba(99, 102, 241, 0.5);
    transform: translateY(-1px);
  }

  .btn-action:disabled { opacity: 0.6; cursor: wait; }

  .btn-action-ghost {
    padding: 6px 12px;
    background: transparent;
    border: 1px solid rgba(255, 255, 255, 0.15);
    color: #cbd5e1;
    border-radius: 6px;
    font-size: 11px;
    cursor: pointer;
  }

  /* Entropy Metrics Grid */
  .entropy-metrics-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 12px;
    margin-bottom: 16px;
  }

  .metric-card {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .m-label { font-size: 11px; color: #94a3b8; }
  .m-val { font-size: 18px; font-weight: 700; color: #f1f5f9; font-family: monospace; }
  .m-val.cyan { color: #22d3ee; }
  .m-val.amber { color: #fbbf24; }
  .m-val.emerald { color: #34d399; }
  .m-unit { font-size: 11px; color: #94a3b8; }
  .m-sub { font-size: 10px; color: #64748b; }

  .bitstream-box {
    background: #0a0e1a;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 12px;
    margin-bottom: 14px;
  }

  .bitstream-header {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: #94a3b8;
    margin-bottom: 8px;
  }

  .source-tag { color: #22d3ee; font-family: monospace; }
  .bitstream-code {
    display: block;
    word-break: break-all;
    font-family: monospace;
    font-size: 12px;
    color: #34d399;
  }

  .explanation-p {
    font-size: 12px;
    color: #94a3b8;
    line-height: 1.5;
    margin: 0;
  }

  /* Ghost HSM */
  .challenge-input-box {
    margin-bottom: 16px;
  }

  .input-label {
    display: block;
    font-size: 12px;
    color: #94a3b8;
    margin-bottom: 6px;
  }

  .challenge-input {
    width: 100%;
    padding: 8px 12px;
    background: rgba(15, 20, 32, 0.8);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 6px;
    color: #f1f5f9;
    font-size: 13px;
    font-family: monospace;
    box-sizing: border-box;
  }

  .hsm-results-card {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .hsm-row {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
    gap: 16px;
  }

  .h-name { color: #94a3b8; }
  .h-val { color: #f1f5f9; text-align: right; }
  .h-val.cyan { color: #22d3ee; }
  .h-val.emerald { color: #34d399; }
  .h-val.highlight { font-weight: 700; color: #34d399; }
  .sig-text { word-break: break-all; max-width: 380px; }

  .hsm-verdict-box {
    margin-top: 6px;
    padding: 10px;
    background: rgba(52, 211, 153, 0.1);
    border: 1px solid rgba(52, 211, 153, 0.3);
    border-radius: 6px;
    display: flex;
    gap: 8px;
    font-size: 12px;
    color: #d1fae5;
  }

  /* Chameleon Drive */
  .stealth-metrics-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 12px;
    margin-bottom: 18px;
  }

  .s-metric {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 12px;
  }

  .s-label { display: block; font-size: 11px; color: #94a3b8; margin-bottom: 4px; }
  .s-val { font-size: 15px; font-weight: 700; color: #f1f5f9; font-family: monospace; }
  .s-val.emerald { color: #34d399; }
  .s-val.cyan { color: #22d3ee; }

  .knock-simulator-card {
    background: #0a0e1a;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    padding: 16px;
    margin-bottom: 14px;
  }

  .knock-title { margin: 0 0 4px; font-size: 13px; font-weight: 700; color: #f1f5f9; }
  .knock-sub { margin: 0 0 12px; font-size: 11px; color: #94a3b8; }

  .knock-steps-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 16px;
  }

  .knock-step-btn {
    padding: 8px 14px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.12);
    color: #cbd5e1;
    border-radius: 6px;
    font-size: 12px;
    font-family: monospace;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .knock-step-btn:hover {
    background: rgba(255, 255, 255, 0.1);
    color: #ffffff;
  }

  .knock-step-btn.completed {
    background: rgba(52, 211, 153, 0.2);
    border-color: #34d399;
    color: #34d399;
    font-weight: 700;
  }

  .ftl-state-display {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px;
    border-radius: 8px;
    transition: all 0.3s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .ftl-state-display.decoy {
    background: rgba(30, 41, 59, 0.5);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }

  .ftl-state-display.unlocked {
    background: rgba(6, 182, 212, 0.18);
    border: 1px solid #06b6d4;
    box-shadow: 0 0 20px rgba(6, 182, 212, 0.25);
  }

  .ftl-status-icon { font-size: 24px; }
  .ftl-title { font-size: 13px; color: #f1f5f9; }
  .ftl-detail { font-size: 11px; color: #94a3b8; margin-top: 2px; }

  /* Arrhenius Thermodynamic Retention */
  .arrhenius-controls-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 16px;
    margin-bottom: 20px;
  }

  .ctrl-slider-group {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ctrl-slider-header {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
  }

  .ctrl-slider-label {
    color: #94a3b8;
    font-weight: 500;
  }

  .ctrl-slider-val {
    font-family: monospace;
    font-weight: 700;
    color: #38bdf8;
  }

  .custom-range {
    width: 100%;
    accent-color: #38bdf8;
    cursor: pointer;
  }

  .slider-ticks {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
    color: #64748b;
  }

  .arrhenius-metrics-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 12px;
    margin-bottom: 16px;
  }

  .a-metric {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .a-label {
    font-size: 11px;
    color: #94a3b8;
    font-weight: 600;
    letter-spacing: 0.05em;
  }

  .a-val {
    font-size: 18px;
    font-weight: 700;
    font-family: monospace;
    color: #f1f5f9;
  }

  .a-val.accent { color: #38bdf8; }
  .a-val.warning { color: #fbbf24; }
  .a-sub { font-size: 10px; color: #64748b; }

  .recommendation-box {
    display: flex;
    gap: 12px;
    padding: 14px;
    background: rgba(56, 189, 248, 0.08);
    border: 1px solid rgba(56, 189, 248, 0.25);
    border-radius: 8px;
    margin-bottom: 20px;
    align-items: flex-start;
  }

  .recommendation-box.alert {
    background: rgba(239, 68, 68, 0.12);
    border-color: rgba(239, 68, 68, 0.4);
  }

  .rec-icon {
    font-size: 20px;
    flex-shrink: 0;
    line-height: 1;
  }

  .rec-body {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rec-title {
    font-size: 13px;
    color: #f1f5f9;
  }

  .rec-p {
    font-size: 12px;
    color: #94a3b8;
    line-height: 1.5;
    margin: 0;
  }

  /* ISPP Simulator */
  .condition-btn-group {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .btn-toggle {
    padding: 6px 12px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.12);
    color: #cbd5e1;
    border-radius: 6px;
    font-size: 12px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-toggle:hover {
    background: rgba(255, 255, 255, 0.1);
    color: #ffffff;
  }

  .btn-toggle.active {
    background: rgba(99, 102, 241, 0.25);
    border-color: #6366f1;
    color: #a5b4fc;
    font-weight: 600;
  }

  .ispp-summary-row {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(160px, 1fr));
    gap: 12px;
    margin-bottom: 16px;
  }

  .ispp-metric {
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 8px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ispp-label {
    font-size: 11px;
    color: #94a3b8;
  }

  .ispp-val {
    font-size: 18px;
    font-weight: 700;
    font-family: monospace;
    color: #f1f5f9;
  }

  .ispp-val.success { color: #22c55e; }
  .ispp-val.warning { color: #fbbf24; }
  .ispp-val.danger { color: #ef4444; }
  .ispp-val.normal { color: #38bdf8; }
  .ispp-sub { font-size: 10px; color: #64748b; }

  .pulse-train-bar {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    padding: 20px 16px 14px;
    background: #0a0e1a;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 10px;
    margin-bottom: 16px;
    overflow-x: auto;
    min-height: 200px;
  }

  .pulse-column {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
    min-width: 44px;
  }

  .pulse-v {
    font-size: 10px;
    font-family: monospace;
    color: #94a3b8;
  }

  .pulse-bar {
    width: 28px;
    border-radius: 4px 4px 0 0;
    transition: height 0.3s ease;
    min-height: 8px;
  }

  .pulse-step {
    font-size: 10px;
    font-family: monospace;
    color: #64748b;
  }

  .pulse-status {
    font-size: 9px;
    font-weight: 700;
    padding: 2px 4px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.05);
    color: #94a3b8;
  }

  .pulse-column.last .pulse-status {
    background: rgba(34, 197, 94, 0.2);
    color: #22c55e;
  }

  .ispp-verdict-box {
    padding: 12px 14px;
    background: rgba(15, 20, 32, 0.7);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    font-size: 12px;
    color: #cbd5e1;
    line-height: 1.5;
    margin-bottom: 20px;
  }

  .ispp-verdict-box p {
    margin: 0;
  }
</style>
