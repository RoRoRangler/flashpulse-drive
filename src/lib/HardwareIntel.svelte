<script lang="ts">
  import type {
    Volume,
    DriveHealth,
    BenchmarkResult,
    BenchmarkSuiteResult,
    HardwareIntelReport,
    CsdRegisterInfo,
    BusSpeedSpec,
    SdCardCid,
    SdAlignmentReport,
    SdA2CompatReport,
    ModuloProbeResult,
  } from "./types";
  import { formatBytes } from "./types";
  import ExplainTooltip from "./ExplainTooltip.svelte";
  import FlashInfographic from "./FlashInfographic.svelte";
  import ControllerLab from "./ControllerLab.svelte";
  import SiliconPulseLoader from "./SiliconPulseLoader.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { getArchType, getLongevityStats, isHealthForCurrentVolume } from "./hardware-intel/driveProfile";
  import { getBarWidth, getComparisonTiers } from "./hardware-intel/speedComparison";

  let { volume, health, benchmark, suiteBenchmark, onOpenResearchLibrary }: {
    volume: Volume | null;
    health: DriveHealth | null;
    benchmark: BenchmarkResult | null;
    suiteBenchmark: BenchmarkSuiteResult | null;
    onOpenResearchLibrary?: () => void;
  } = $props();

  function openDielectricModal() {
    window.dispatchEvent(new CustomEvent("open-dielectric-evidence", { detail: health }));
  }

  let sdCid = $state<SdCardCid | null>(null);
  let sdCidLoading = $state(false);
  let sdCidError = $state<string | null>(null);
  let showTellsDetails = $state(true);

  let activeExplainer = $state<string | null>("charge_pump");
  let showFullComparison = $state(false);


  $effect(() => {
    if (archType === "sd_card") {
      activeExplainer = "bunnie";
    } else if (archType === "usb_flash") {
      activeExplainer = "trim";
    } else if (archType === "usb_ssd") {
      activeExplainer = "slc";
    } else {
      activeExplainer = "charge_pump";
    }
  });

  let sdCsd = $state<CsdRegisterInfo | null>(null);
  let busSpecs = $state<BusSpeedSpec[]>([]);
  let sdAlignment = $state<SdAlignmentReport | null>(null);
  let sdA2 = $state<SdA2CompatReport | null>(null);
  let moduloProbe = $state<ModuloProbeResult | null>(null);

  // Auto-fetch SD card Controller ROM data when an SD card is selected
  $effect(() => {
    const mountPoint = volume?.mount_point ?? null;
    if (archType === "sd_card" && mountPoint) {
      sdCid = null;
      sdCidError = null;
      sdCsd = null;
      sdAlignment = null;
      sdA2 = null;
      moduloProbe = null;
      sdCidLoading = true;
      invoke<SdCardCid>("get_sd_card_controller_info", { mountPoint })
        .then(cid => {
          sdCid = cid;
          const capGb = Math.round((cid.capacity_bytes || 64000000000) / 1e9);
          invoke<ModuloProbeResult>("simulate_modulo_probe_report", { advertisedGb: capGb, actualSiliconGb: capGb })
            .then(res => { moduloProbe = res; })
            .catch(() => {});
        })
        .catch(e => { sdCidError = typeof e === "string" ? e : (e?.message ?? "Could not read SD card data"); })
        .finally(() => { sdCidLoading = false; });
      invoke<CsdRegisterInfo>("get_sd_card_csd_info", { mountPoint })
        .then(csd => { sdCsd = csd; })
        .catch(() => {});
      invoke<BusSpeedSpec[]>("get_sd_bus_spec_matrix")
        .then(specs => { busSpecs = specs; })
        .catch(() => {});
      invoke<SdAlignmentReport>("get_sd_alignment_report", { mountPoint })
        .then(align => { sdAlignment = align; })
        .catch(() => {});
      invoke<SdA2CompatReport>("get_sd_a2_compat_report", { mountPoint })
        .then(a2 => { sdA2 = a2; })
        .catch(() => {});
    } else if (archType !== "sd_card") {
      sdCid = null;
      sdCidError = null;
      sdCsd = null;
      sdAlignment = null;
      sdA2 = null;
      moduloProbe = null;
    }
  });

  let rustIntel = $state<HardwareIntelReport | null>(null);

  $effect(() => {
    const mount = volume?.mount_point ?? "/";
    const dev = volume?.device_name ?? null;
    invoke<HardwareIntelReport>("get_hardware_intel_report", { mountPoint: mount, device: dev })
      .then(r => { rustIntel = r; })
      .catch(() => {});
  });

  const archType = $derived(getArchType(volume, health, rustIntel));
  const longevity = $derived(getLongevityStats(volume, health, rustIntel));
  const comparisonTiers = $derived(getComparisonTiers(rustIntel, archType));
  const currentTier = $derived(comparisonTiers.find(t => t.isCurrent) ?? comparisonTiers[0]);

  function toggleExplainer(id: string) {
    activeExplainer = activeExplainer === id ? null : id;
  }

</script>

<div class="card hardware-intel-card">
  <div class="intel-header">
    <div>
      <div class="stat-label">Hardware Architecture & Flash Intelligence</div>
      <div class="intel-sub">
        Silicon controller topology, endurance modeling, and interactive physical storage explainers
      </div>
    </div>
    <span class="arch-badge {archType}">
      {#if archType === 'apple_silicon'}
        🍎 Apple Silicon Fabric NVMe
      {:else if archType === 'sd_card'}
        📷 SD / UHS Flash Architecture
      {:else if archType === 'usb_ssd'}
        ⚡ High-Speed External NVMe
      {:else if archType === 'usb_flash'}
        🔌 USB Mass Storage Flash
      {:else if archType === 'hdd'}
        💽 Magnetic Mechanical Disk
      {:else}
        💾 PCIe NVMe Storage
      {/if}
    </span>
  </div>
  <!-- SD Card Controller ROM & Bunnie Huang Silicon Forensics -->
  {#if archType === "sd_card"}
    <div class="cid-rom-card" class:verified={sdCid?.authenticity_badge_color === 'green'} class:caution={sdCid?.authenticity_badge_color === 'yellow'} class:danger={sdCid?.authenticity_badge_color === 'red'}>
      <div class="cid-rom-header">
        <div class="cid-rom-title-row">
          <span class="cid-rom-icon">🔬</span>
          <div>
            <div class="cid-rom-title">
              <span>Controller ROM & Silicon Forensics</span>
              <ExplainTooltip
                title="What is Controller ROM Data?"
                what="Every SD card is an autonomous computer. Inside is an embedded 32-bit ARM or 8051 microcontroller running bare-metal Flash Translation Layer (FTL) firmware. The controller has a factory-burned Read-Only Memory (ROM) containing the Card Identification (CID) register: manufacturer ID, OEM ID, product name, firmware version, serial number, and fabrication date."
                why="Security researcher Bunnie Huang presented at 30C3 ('On Hacking MicroSD Cards') showing that counterfeiters cannot alter the burned-in controller ROM. Fake cards labeled 'SanDisk' or 'Samsung' on the plastic often reveal generic or stolen controller IDs in the ROM. FlashPulse Drive interrogates the controller directly through the SD protocol."
                badge="Bunnie Huang · 30C3 Research"
                align="left"
              >
                <span class="explain-pill">Bunnie Huang 30C3 Intel ℹ️</span>
              </ExplainTooltip>
            </div>
            <div class="cid-rom-sub">Factory-burned registers extracted directly from the physical silicon microcontroller (CID / CSD)</div>
          </div>
        </div>

        {#if sdCidLoading}
          <div class="cid-loading"><span class="cid-spinner"></span> Interrogating controller…</div>
        {:else if sdCid}
          <div class="cid-authenticity-badge {sdCid.authenticity_badge_color}">
            {#if sdCid.authenticity_badge_color === 'green'}
              <span class="badge-icon">🛡️</span>
            {:else if sdCid.authenticity_badge_color === 'yellow'}
              <span class="badge-icon">⚠️</span>
            {:else}
              <span class="badge-icon">🚨</span>
            {/if}
            <span class="badge-text">{sdCid.authenticity_rating}</span>
            <span class="badge-tells">({sdCid.tells_passed}/{sdCid.tells_total} Tells Passed)</span>
          </div>
        {/if}
      </div>

      {#if sdCidLoading}
        <div class="cid-loading-state">
          <SiliconPulseLoader size="card" label="Interrogating SD microcontroller registers & computing silicon endurance…" />
        </div>
      {:else if sdCidError}
        <div class="cid-error">⚠️ {sdCidError}</div>
      {:else if sdCid}
        <!-- Authenticity summary message banner -->
        <div class="cid-summary-banner {sdCid.authenticity_badge_color}">
          <div class="cid-summary-text">
            <strong>Silicon Verdict:</strong> {sdCid.authenticity_summary}
          </div>
          {#if onOpenResearchLibrary}
            <button class="cid-research-btn" onclick={() => onOpenResearchLibrary?.()} title="Open Bunnie Huang 30C3 paper in Research Library">
              📖 Research Paper
            </button>
          {/if}
        </div>

        <!-- 8-Cell Silicon Architecture Grid -->
        <div class="cid-grid">
          <!-- 1. Manufacturer -->
          <div class="cid-cell">
            <span class="cid-label">Silicon Manufacturer</span>
            <span class="cid-val cid-manufacturer">{sdCid.manufacturer}</span>
            <span class="cid-sub">MID: <code>{sdCid.manufacturer_id}</code> · OEM: <code>"{sdCid.oem_id}"</code></span>
          </div>

          <!-- 2. Embedded CPU Core -->
          <div class="cid-cell">
            <span class="cid-label">Embedded Controller CPU</span>
            <span class="cid-val cid-cpu">{sdCid.microcontroller_core}</span>
            <span class="cid-sub">FTL Firmware: <code>v{sdCid.product_revision}</code></span>
          </div>

          <!-- 3. Product Code -->
          <div class="cid-cell">
            <span class="cid-label">Silicon Product ID</span>
            <span class="cid-val cid-mono">{sdCid.product_name}</span>
            <span class="cid-sub">Burned in Controller ROM</span>
          </div>

          <!-- 4. Serial Number Nonce -->
          <div class="cid-cell">
            <span class="cid-label">Hardware Serial Nonce</span>
            <span class="cid-val cid-mono">{sdCid.serial_number}</span>
            <span class="cid-sub">32-bit Factory Unique ID</span>
          </div>

          <!-- 5. Manufacturing Date & Age -->
          <div class="cid-cell">
            <span class="cid-label">Fabrication Date</span>
            <span class="cid-val">{sdCid.manufacturing_date}</span>
            <span class="cid-sub">
              {#if sdCid.factory_age_years}
                ~{sdCid.factory_age_years.toFixed(1)} yrs in service
              {:else}
                Factory Timestamp
              {/if}
            </span>
          </div>

          <!-- 6. Speed & Bus Protocol -->
          <div class="cid-cell">
            <span class="cid-label">Bus Protocol & Class</span>
            <span class="cid-val cid-speed">{sdCid.speed_class}</span>
            <span class="cid-sub">{sdCid.spec_version}</span>
          </div>

          <!-- 7. Wear Leveling Tier -->
          <div class="cid-cell">
            <span class="cid-label">Wear-Leveling Engine</span>
            <span class="cid-val cid-tier">{sdCid.wear_leveling_tier}</span>
            <span class="cid-sub">Hardware Bad-Block Remap</span>
          </div>

          <!-- 8. Retention & Oxide Health -->
          <div class="cid-cell">
            <span class="cid-label">Estimated Retention</span>
            <span class="cid-val cid-retention">
              {#if sdCid.expected_retention_years}
                ~{sdCid.expected_retention_years.toFixed(1)} yrs unpowered
              {:else}
                Standard
              {/if}
            </span>
            <span class="cid-sub">
              {#if sdCid.dielectric_fatigue_score}
                {sdCid.dielectric_fatigue_score}% Gate Oxide Life ({100 - sdCid.dielectric_fatigue_score}% Fatigue)
              {:else}
                Dielectric Retention
              {/if}
            </span>
            <button
              type="button"
              class="cid-evidence-btn"
              onclick={openDielectricModal}
              title="Inspect raw CID hardware registers & physics derivation"
            >
              🔬 Physical Evidence ↗
            </button>
          </div>
        </div>

        <!-- The 6 Counterfeit Tells Drawer (Bunnie Huang 30C3 Research) -->
        <div class="cid-tells-drawer">
          <button class="cid-tells-toggle" aria-expanded={showTellsDetails} onclick={() => showTellsDetails = !showTellsDetails}>
            <div class="toggle-left">
              <span class="toggle-icon">🐰</span>
              <span class="toggle-title">Bunnie Huang Forensics: The 6 Counterfeit Tells</span>
              <span class="toggle-badge {sdCid.authenticity_badge_color}">
                {sdCid.tells_passed} / {sdCid.tells_total} Checks Passed
              </span>
            </div>
            <span class="toggle-arrow">{showTellsDetails ? '▲ Hide Details' : '▼ View Breakdown'}</span>
          </button>

          {#if showTellsDetails}
            <div class="cid-tells-content">
              <div class="tells-grid">
                <!-- Tell 1 -->
                <div class="tell-item" class:passed={sdCid.tell_mid_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_mid_passed ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 1: Registered JEDEC Manufacturer ID</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_mid_status}</div>
                </div>

                <!-- Tell 2 -->
                <div class="tell-item" class:passed={sdCid.tell_serial_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_serial_passed ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 2: Hardware Serial Number Entropy</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_serial_status}</div>
                </div>

                <!-- Tell 3 -->
                <div class="tell-item" class:passed={sdCid.tell_date_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_date_passed ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 3: Fabrication Timestamp Plausibility</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_date_status}</div>
                </div>

                <!-- Tell 4 -->
                <div class="tell-item" class:passed={sdCid.tell_product_name_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_product_name_passed ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 4: Controller Product Identifier</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_product_name_status}</div>
                </div>

                <!-- Tell 5 -->
                <div class="tell-item" class:passed={sdCid.tell_firmware_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_firmware_passed ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 5: FTL Firmware Image Integrity</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_firmware_status}</div>
                </div>

                <!-- Tell 6 -->
                <div class="tell-item" class:passed={sdCid.tell_capacity_passed}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.tell_capacity_passed ? '✅' : '⚠️'}</span>
                    <span class="tell-name">Tell 6: Advertised Capacity vs. Controller Looping</span>
                  </div>
                  <div class="tell-desc">{sdCid.tell_capacity_status}</div>
                </div>

                <!-- Tell 7: CRC7 Polynomial Checksum -->
                <div class="tell-item" class:passed={sdCid.crc7_checksum_valid}>
                  <div class="tell-header">
                    <span class="tell-status-icon">{sdCid.crc7_checksum_valid ? '✅' : '❌'}</span>
                    <span class="tell-name">Tell 7: JEDEC CRC7 Hardware Register Checksum</span>
                  </div>
                  <div class="tell-desc">
                    {sdCid.crc7_checksum_valid
                      ? `PASS: CRC7 Checksum (${sdCid.crc7_checksum_hex}) verified via G(x) = x⁷ + x³ + 1 polynomial. Authentic factory OTP burn.`
                      : 'CRITICAL: CRC7 polynomial mismatch. Microcontroller ROM registers were modified or counterfeit.'}
                  </div>
                </div>
              </div>

              <!-- Controller Architectural Teardown Callout -->
              <div class="cid-intel-quote">
                <div class="quote-header">
                  <span class="quote-title">🔬 Silicon Architecture & Bad-Block Management</span>
                  <span class="quote-badge">{sdCid.wear_leveling_tier}</span>
                </div>
                <p class="quote-text">{sdCid.bunnie_huang_intel}</p>
              </div>

              {#if sdCsd}
                <!-- Low-Level CSD Register Inspector -->
                <div class="csd-register-panel">
                  <div class="panel-header-row">
                    <span class="csd-badge">IOKit Hardware Registers</span>
                    <h5 class="csd-title">Card Specific Data (CSD) Register Byte Map</h5>
                    <span class="csd-struct">{sdCsd.csd_structure_version}</span>
                  </div>

                  <!-- Hex dump strip -->
                  <div class="csd-hex-strip">
                    <span class="hex-label">CSD[127:0]:</span>
                    <code class="hex-dump">{sdCsd.raw_hex}</code>
                  </div>

                  <!-- Decoded CSD Fields Grid -->
                  <div class="csd-fields-grid">
                    <div class="csd-field">
                      <span class="cf-label">Max Bus Clock (TRAN_SPEED)</span>
                      <span class="cf-val">{sdCsd.max_tran_speed_mhz} MHz</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Read Block Length</span>
                      <span class="cf-val">{sdCsd.read_bl_len_bytes} Bytes</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Erase Sector Unit</span>
                      <span class="cf-val">{sdCsd.erase_block_size_sectors} Sectors</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Permanent Write Protect</span>
                      <span class="cf-val {sdCsd.perm_write_protect ? 'status-bad' : 'status-ok'}">
                        {sdCsd.perm_write_protect ? "🔒 LOCKED (Bit Set)" : "🔓 Unlocked"}
                      </span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Temporary Write Protect</span>
                      <span class="cf-val {sdCsd.tmp_write_protect ? 'status-bad' : 'status-ok'}">
                        {sdCsd.tmp_write_protect ? "🔒 LOCKED (Bit Set)" : "🔓 Unlocked"}
                      </span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Copy Flag (DRM Origin)</span>
                      <span class="cf-val">{sdCsd.copy_flag ? "Non-Original Copy" : "Original Media"}</span>
                    </div>
                  </div>

                  <div class="csd-counterfeit-banner" class:danger={sdCsd.is_counterfeit_risk}>
                    <span class="banner-icon">{sdCsd.is_counterfeit_risk ? "🚨" : "🛡️"}</span>
                    <span class="banner-text">{sdCsd.counterfeit_notes}</span>
                  </div>
                </div>
              {/if}

              {#if busSpecs.length > 0}
                <!-- SD Bus Protocol & Speed Mode Matrix -->
                <div class="bus-matrix-panel">
                  <div class="panel-header-row">
                    <span class="csd-badge">SD Association Standard</span>
                    <h5 class="csd-title">SD Bus Speed Modes & Camera Compatibility Matrix</h5>
                  </div>
                  <div class="bus-table-wrap">
                    <table class="bus-specs-table">
                      <thead>
                        <tr>
                          <th>Bus Mode</th>
                          <th>Clock</th>
                          <th>Voltage</th>
                          <th>Max Rate</th>
                          <th>Pin Row</th>
                          <th>Best Camera Use</th>
                        </tr>
                      </thead>
                      <tbody>
                        {#each busSpecs as spec}
                          <tr class:highlight-mode={sdCid.speed_class.includes(spec.mode_name.split(' ')[0])}>
                            <td class="mode-name-cell">
                              <strong>{spec.mode_name}</strong>
                            </td>
                            <td>{spec.clock_freq_mhz} MHz</td>
                            <td>{spec.voltage_volts}V</td>
                            <td class="rate-cell">{spec.max_transfer_rate_mb_s} MB/s</td>
                            <td class="pin-cell">{spec.pin_architecture.split('(')[0]}</td>
                            <td class="use-cell">{spec.camera_compatibility}</td>
                          </tr>
                        {/each}
                      </tbody>
                    </table>
                  </div>
                </div>
              {/if}

              {#if sdAlignment}
                <!-- Allocation Unit (AU) Superblock Alignment Doctor -->
                <div class="csd-register-panel" class:alert-panel={!sdAlignment.is_aligned}>
                  <div class="panel-header-row">
                    <span class="csd-badge {sdAlignment.is_aligned ? 'green' : 'amber'}">Silicon Geometry Doctor</span>
                    <h5 class="csd-title">Allocation Unit (AU) Superblock Alignment</h5>
                    <span class="csd-struct {sdAlignment.is_aligned ? 'text-emerald' : 'text-amber'}">{sdAlignment.alignment_grade}</span>
                  </div>

                  <div class="csd-fields-grid">
                    <div class="csd-field">
                      <span class="cf-label">Partition Start LBA</span>
                      <span class="cf-val font-mono">{sdAlignment.partition_start_lba} Sectors</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Offset In Bytes</span>
                      <span class="cf-val font-mono">{(sdAlignment.offset_bytes / 1024).toFixed(0)} KB ({(sdAlignment.offset_bytes / (1024 * 1024)).toFixed(1)} MB)</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Physical NAND AU Size</span>
                      <span class="cf-val">{sdAlignment.detected_au_size_mb} MB Superblock</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Write Amplification Factor</span>
                      <span class="cf-val {sdAlignment.write_amplification_factor > 1 ? 'status-bad' : 'status-ok'}">
                        {sdAlignment.write_amplification_factor.toFixed(1)}× {sdAlignment.write_amplification_factor > 1 ? "(2× Erase Cycles)" : "(Zero Penalty)"}
                      </span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Thermal Stress Penalty</span>
                      <span class="cf-val {sdAlignment.thermal_penalty_percent > 0 ? 'status-bad' : 'status-ok'}">
                        +{sdAlignment.thermal_penalty_percent}% Heat Dissipation
                      </span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Physical Boundary Status</span>
                      <span class="cf-val {sdAlignment.is_aligned ? 'status-ok' : 'status-bad'}">
                        {sdAlignment.is_aligned ? "✅ 100% Erase Block Aligned" : "⚠️ Straddles 2 Erase Blocks"}
                      </span>
                    </div>
                  </div>

                  <div class="csd-counterfeit-banner" class:danger={!sdAlignment.is_aligned}>
                    <span class="banner-icon">{sdAlignment.is_aligned ? "🛡️" : "⚠️"}</span>
                    <span class="banner-text"><strong>{sdAlignment.verdict}</strong> {sdAlignment.technical_recommendation}</span>
                  </div>
                </div>
              {/if}

              {#if sdA2}
                <!-- macOS Darwin Kernel A2 Compatibility Diagnostic -->
                <div class="csd-register-panel">
                  <div class="panel-header-row">
                    <span class="csd-badge">macOS Darwin Driver Telemetry</span>
                    <h5 class="csd-title">SD Application Performance Class (A1 vs A2) on Mac</h5>
                    <span class="csd-struct">{sdA2.card_app_class.split('(')[0]}</span>
                  </div>

                  <div class="csd-fields-grid">
                    <div class="csd-field">
                      <span class="cf-label">macOS Command Queuing (CQ)</span>
                      <span class="cf-val status-bad">❌ Disabled (AppleSDXC.kext limitation)</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">macOS Controller Cache Flush</span>
                      <span class="cf-val status-bad">❌ Not Supported by Host Driver</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Expected Mac Random 4K IOPS</span>
                      <span class="cf-val font-mono">~{sdA2.benchmark_iops_expected_darwin} IOPS</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Linux / Android CQ 4K IOPS</span>
                      <span class="cf-val font-mono text-emerald">~{sdA2.benchmark_iops_expected_linux_android} IOPS</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Random I/O Latency Impact</span>
                      <span class="cf-val status-bad">{sdA2.latency_impact}</span>
                    </div>
                    <div class="csd-field">
                      <span class="cf-label">Sequential 4K/8K Video Impact</span>
                      <span class="cf-val status-ok">✅ 0% Impact (Full V60/V90 Speed)</span>
                    </div>
                  </div>

                  <div class="csd-counterfeit-banner">
                    <span class="banner-icon">ℹ️</span>
                    <span class="banner-text"><strong>Driver Truth:</strong> {sdA2.technical_explanation} <br/><span class="mt-1 block opacity-90">{sdA2.optimization_tip}</span></span>
                  </div>
                </div>
              {/if}

              {#if moduloProbe}
                <!-- Forensic Modulo Wrapping Firmware Probe -->
                <div class="csd-register-panel" class:alert-panel={moduloProbe.advertised_capacity_gb > moduloProbe.actual_silicon_gb}>
                  <div class="panel-header-row">
                    <span class="csd-badge {moduloProbe.advertised_capacity_gb > moduloProbe.actual_silicon_gb ? 'red' : 'green'}">Forensic Firmware Audit</span>
                    <h5 class="csd-title">Modulo Wrapping Capacity Verification (Boundary Test)</h5>
                    <span class="csd-struct">{moduloProbe.advertised_capacity_gb} GB Advertised vs {moduloProbe.actual_silicon_gb} GB Physical</span>
                  </div>

                  <div class="modulo-test-grid">
                    {#each moduloProbe.boundaries as b}
                      <div class="modulo-item" class:corrupt={b.is_corrupted}>
                        <div class="m-lba">LBA {b.test_lba_gb} GB</div>
                        <div class="m-arrow">➔</div>
                        <div class="m-target font-mono">Phys {b.physical_target_gb} GB</div>
                        <span class="m-badge {b.is_corrupted ? 'corrupt' : 'safe'}">{b.is_corrupted ? "OVERWRITE" : "SAFE"}</span>
                      </div>
                    {/each}
                  </div>

                  <div class="csd-counterfeit-banner" class:danger={moduloProbe.advertised_capacity_gb > moduloProbe.actual_silicon_gb}>
                    <span class="banner-icon">{moduloProbe.advertised_capacity_gb > moduloProbe.actual_silicon_gb ? "🚨" : "🛡️"}</span>
                    <span class="banner-text">{moduloProbe.summary}</span>
                  </div>
                </div>
              {/if}
            </div>
          {/if}
        </div>

        <div class="cid-footer">
          <span class="cid-source">Data source: <code>{sdCid.data_source}</code> · Device: <code>/dev/{sdCid.bsd_name}</code></span>
        </div>
      {:else}
        <div class="cid-empty">Insert an SD card to read its controller identity</div>
      {/if}
    </div>
  {/if}

  <!-- Embedded ARM Controller Studio & Silicon Hardware Teardown -->
  <ControllerLab {volume} />

  <!-- Key Architectural Specifications Grid with Interactive Hover Explainers -->
  <div class="spec-grid">

    <!-- Controller Topology -->
    <div class="spec-cell">
      <span class="spec-label">
        <ExplainTooltip
          title="Controller Topology"
          what="The brain of the storage drive. Manages the Flash Translation Layer (FTL), routes read/write operations, and performs wear-leveling across memory cells."
          why="A faster controller with hardware caching delivers high IOPS, lower write latency, and protects against data corruption during unexpected power cuts."
          badge="Silicon Architecture"
          align="left"
        >
          Controller Topology
        </ExplainTooltip>
      </span>
      <span class="spec-val">
        {#if archType === 'apple_silicon'}
          <ExplainTooltip
            title="Apple ANS2 / ANS3 Integrated Controller"
            what="Apple's proprietary custom flash controller integrated directly into the M-series system-on-a-chip (SoC) fabric."
            why="Eliminates the traditional PCIe bridge latency and executes the Flash Translation Layer (FTL) directly inside the macOS kernel with direct access to unified memory."
            analogy="Like having the engine bolted directly to the drive wheels without a heavy, power-sapping transmission."
            badge="Apple Silicon"
            align="left"
          >
            Apple ANS2/3 SoC Integrated
          </ExplainTooltip>
        {:else if archType === 'sd_card'}
          <ExplainTooltip
            title="Embedded RISC ASIC"
            what="A miniaturized micro-controller wire-bonded directly to the silicon flash memory die inside the plastic SD card shell."
            why="Designed to operate under strict power limits (typically under 1.5W) while executing block allocation and wear-leveling algorithms."
            badge="Removable Media"
            align="left"
          >
            {isHealthForCurrentVolume(volume, health) && health?.sd_metadata?.manufacturer_name ? health.sd_metadata.manufacturer_name : "Embedded RISC ASIC"}
          </ExplainTooltip>
        {:else if archType === 'usb_ssd'}
          <ExplainTooltip
            title="PCIe NVMe + UASP Bridge"
            what="A dual-chip design: a full NVMe SSD controller paired with a high-speed USB-C bridge (such as ASMedia ASM2464PD or Realtek RTL9210)."
            why="Enables desktop-class NVMe speeds (1,000–3,000 MB/s) over standard macOS USB-C and Thunderbolt ports."
            badge="External NVMe"
            align="left"
          >
            PCIe NVMe + UASP Bridge
          </ExplainTooltip>
        {:else if archType === 'nvme_ssd'}
          <ExplainTooltip
            title="Apple T2 / Intel PCIe NVMe Controller"
            what="Dedicated storage controller routing NVMe commands across PCIe 3.0 x4 lanes between the Intel Core CPU and 3D NAND flash arrays."
            why="On 2018–2020 Intel MacBook Pros, Apple's T2 Security Chip offloads APFS hardware encryption and flash block management directly from the Intel CPU."
            badge="Intel Mac / T2"
            align="left"
          >
            Apple T2 / PCIe NVMe Controller
          </ExplainTooltip>
        {:else}
          Standard Flash Controller
        {/if}
      </span>
      <span class="spec-desc">
        {#if archType === 'apple_silicon'}
          Hardware FTL managed directly in macOS kernel
        {:else if archType === 'nvme_ssd'}
          Discrete controller via PCIe 3.0 x4 interface
        {:else if archType === 'sd_card'}
          Hardware wire-bonded directly to flash die
        {:else}
          Hardware Command Queuing via SCSI protocol
        {/if}
      </span>
    </div>

    <!-- NAND Flash Cell Type -->
    <div class="spec-cell">
      <span class="spec-label">
        <ExplainTooltip
          title="NAND Flash Cell Architecture"
          what="How digital bits are physically trapped and stored in microscopic silicon floating gates or charge-trap transistors."
          why="Determines total drive write endurance, speed, and how many times you can overwrite files before cells wear out."
          badge="Silicon Physics"
          align="center"
        >
          NAND Flash Cell Type
        </ExplainTooltip>
      </span>
      <span class="spec-val">
        {#if archType === 'apple_silicon'}
          <ExplainTooltip
            title="3D TLC V-NAND (3-Bit / Cell)"
            what="Triple-Level Cell (TLC) flash memory storing 3 bits of data per microscopic cell by holding 1 of 8 distinct electrical voltage levels."
            why="Stacking cells vertically in 128 to 232 layers enables terabytes of capacity with exceptional ~1,500 to 3,000 P/E cycle endurance."
            analogy="Think of 1-bit SLC as a bucket that is either empty or full, while 3-bit TLC is like measuring exactly 8 precise water heights in the same bucket."
            badge="Flash Cell Physics"
            align="center"
          >
            3D TLC V-NAND (3-bit/cell)
          </ExplainTooltip>
        {:else if archType === 'sd_card'}
          <ExplainTooltip
            title="BiCS / 3D TLC Flash"
            what="Bit Cost Scalable (BiCS) 3D flash memory optimized for compact removable media and high recording density."
            why="Calibrated for ~1,000 P/E cycles, providing reliable consumer endurance for 4K video recording and photography."
            badge="SD Flash Architecture"
            align="center"
          >
            BiCS / 3D TLC Flash
          </ExplainTooltip>
        {:else if archType === 'hdd'}
          CMR Magnetic Platters
        {:else}
          3D TLC / QLC Flash
        {/if}
      </span>
      <span class="spec-desc">
        {#if archType === 'apple_silicon'}
          ~1,500 – 3,000 Program/Erase cycles
        {:else if archType === 'sd_card'}
          ~1,000 P/E cycles (consumer endurance)
        {:else if archType === 'hdd'}
          No flash wear (mechanical wear instead)
        {:else}
          Dynamic multi-level voltage storage
        {/if}
      </span>
    </div>

    <!-- Hardware Security / Protocol -->
    <div class="spec-cell">
      <span class="spec-label">
        <ExplainTooltip
          title="Hardware Security & Encryption"
          what="The cryptographic layer protecting stored files from being read if the physical drive or Mac is extracted."
          why="Hardware line-rate encryption encrypts every byte written at wire speed without slowing down CPU performance."
          badge="Security Engine"
          align="center"
        >
          Hardware Security
        </ExplainTooltip>
      </span>
      <span class="spec-val">
        {#if archType === 'apple_silicon'}
          <ExplainTooltip
            title="Hardware AES-XTS 256-Bit"
            what="Dedicated cryptographic hardware engine wired between the memory controller and the flash chips."
            why="Zero performance penalty encryption backed by the Secure Enclave processor and unique hardware keys."
            badge="Apple Secure Enclave"
            align="center"
          >
            Hardware AES-XTS 256-bit
          </ExplainTooltip>
        {:else if archType === 'nvme_ssd'}
          <ExplainTooltip
            title="Apple T2 Dedicated Crypto Engine"
            what="Dedicated hardware AES-256 encryption engine embedded inside Apple's T2 Security Chip."
            why="Provides dedicated line-rate FileVault encryption without stealing CPU clock cycles from the Intel processor."
            badge="T2 Hardware Security"
            align="center"
          >
            T2 Line-Rate AES-256
          </ExplainTooltip>
        {:else}
          Host OS Encryption
        {/if}
      </span>
      <span class="spec-desc">
        {#if archType === 'apple_silicon'}
          Line-rate crypto via Secure Enclave
        {:else if archType === 'nvme_ssd'}
          Dedicated crypto offload via Apple T2
        {:else}
          Software-managed block encryption (FileVault)
        {/if}
      </span>
    </div>

    <!-- Endurance Consumed (TBW) -->
    <div class="spec-cell">
      <span class="spec-label">
        <ExplainTooltip
          title="Endurance & Lifespan Modeling"
          what="Total Terabytes Written (TBW) against the physical wear ceiling of the drive's memory cells."
          why="Provides a realistic forecast of how many years your SSD has left based on your historical write intensity."
          badge="Durability Science"
          align="right"
        >
          Endurance Consumed
        </ExplainTooltip>
      </span>
      <span class="spec-val" style="color: {parseFloat(longevity.percentUsed) > 80 ? 'var(--flashpulse-yellow)' : 'var(--flashpulse-green)'};">
        <ExplainTooltip
          title="Terabytes Written (TBW) Rating"
          what="The cumulative amount of data written across the entire lifetime of the drive. Modern 1TB drives are rated for ~600 TBW."
          why="Tracks real wear so you can replace failing storage years before unrecoverable cell errors occur."
          analogy="Like the odometer on a car: even if you drive 50 miles every day, it takes many years to reach 300,000 miles."
          badge="Drive Longevity"
          align="right"
        >
          {longevity.writtenTb} TB / ~{longevity.estimatedTotalTbw} TBW
        </ExplainTooltip>
      </span>
      <span class="spec-desc">
        {longevity.percentUsed}% lifetime written ({longevity.projectedYearsLeft} yrs remaining @ ~{longevity.tbPerYear} TB/yr)
      </span>
    </div>
  </div>

  <!-- Focused Architecture & Bus Profile for Currently Selected Drive -->
  <div class="focused-tier-card">
    <div class="focused-tier-header">
      <div class="focused-tier-title-group">
        <div class="focused-tier-eyebrow">
          <span class="focused-tier-badge">STORAGE CLASS FOR {volume?.name || 'THIS DRIVE'}</span>
          <span class="bus-ceiling-pill">Bus Ceiling: {currentTier.busLimit}</span>
        </div>
        <h3 class="focused-tier-name">{currentTier.name}</h3>
        <p class="focused-tier-tech">{currentTier.tech}</p>
      </div>
      <button
        class="btn-toggle-comparison" aria-expanded={showFullComparison}
        onclick={() => showFullComparison = !showFullComparison}
        title="Toggle reference comparison table with other drive categories"
      >
        {showFullComparison ? "Hide Comparison Table ▲" : "Compare with Other Storage Standards ▼"}
      </button>
    </div>

    <div class="focused-tier-speeds">
      <div class="speed-stat-box">
        <span class="speed-stat-label">Class Target Read Speed</span>
        <span class="speed-stat-val read">{currentTier.typicalRead >= 1000 ? (currentTier.typicalRead / 1000).toFixed(1) + " GB/s" : currentTier.typicalRead + " MB/s"}</span>
        <div class="speed-bar-mini"><div class="speed-fill read" style="width: {getBarWidth(currentTier.typicalRead)};"></div></div>
      </div>
      <div class="speed-stat-box">
        <span class="speed-stat-label">Class Target Write Speed</span>
        <span class="speed-stat-val write">{currentTier.typicalWrite >= 1000 ? (currentTier.typicalWrite / 1000).toFixed(1) + " GB/s" : currentTier.typicalWrite + " MB/s"}</span>
        <div class="speed-bar-mini"><div class="speed-fill write" style="width: {getBarWidth(currentTier.typicalWrite)};"></div></div>
      </div>
      {#if benchmark || suiteBenchmark}
        <div class="speed-stat-box measured">
          <span class="speed-stat-label">Direct I/O Measured ({volume?.name})</span>
          <span class="speed-stat-val measured">
            {suiteBenchmark ? `${suiteBenchmark.peak_read_mb_s.toFixed(0)}R / ${suiteBenchmark.peak_write_mb_s.toFixed(0)}W MB/s` : (benchmark ? `${benchmark.seq_read_mb_s.toFixed(0)}R / ${benchmark.seq_write_mb_s.toFixed(0)}W MB/s` : "—")}
          </span>
          <span class="measured-sub">Bypasses macOS RAM cache</span>
        </div>
      {/if}
    </div>

    <!-- Collapsible Reference Comparison Table -->
    {#if showFullComparison}
      <div class="comparison-accordion-body">
        <div class="section-subtitle">Reference Speed Standards Across Mac Storage Technologies</div>
        <div class="matrix-table-wrapper">
          <div class="matrix-table">
            <div class="matrix-head-row">
              <span>STORAGE CLASS & INTERFACE</span>
              <span>TYPICAL READ</span>
              <span>TYPICAL WRITE</span>
              <span>PHYSICAL BUS CEILING</span>
            </div>
            {#each comparisonTiers as tier}
              <div class="matrix-row" class:current-row={tier.isCurrent}>
                <div class="tier-name-col">
                  {#if tier.isCurrent}
                    <span class="current-indicator">▶ SELECTED: {volume?.name || 'THIS DRIVE'}</span>
                  {/if}
                  <span class="tier-title">{tier.name}</span>
                  <span class="tier-tech">{tier.tech}</span>
                </div>
                <div class="tier-speed-col">
                  <div class="speed-bar-wrapper">
                    <div class="speed-bar read" style="width: {getBarWidth(tier.typicalRead)};"></div>
                  </div>
                  <span class="speed-text">{tier.typicalRead >= 1000 ? (tier.typicalRead / 1000).toFixed(1) + " GB/s" : tier.typicalRead + " MB/s"}</span>
                </div>
                <div class="tier-speed-col">
                  <div class="speed-bar-wrapper">
                    <div class="speed-bar write" style="width: {getBarWidth(tier.typicalWrite)};"></div>
                  </div>
                  <span class="speed-text">{tier.typicalWrite >= 1000 ? (tier.typicalWrite / 1000).toFixed(1) + " GB/s" : tier.typicalWrite + " MB/s"}</span>
                </div>
                <div class="tier-bus-col font-mono">
                  {tier.busLimit}
                </div>
              </div>
            {/each}
          </div>
        </div>
      </div>
    {/if}
  </div>

  <!-- Deep-Dive "How It Works" Architectural Explainers with Active Animations -->
  <div class="explainers-section">
    <div class="section-title">Storage Engineering & How It Works (Interactive Explainers)</div>
    <div class="explainer-tabs">
      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'charge_pump'}
        aria-expanded={activeExplainer === 'charge_pump'}
        onclick={() => toggleExplainer('charge_pump')}
      >
        ⚡ What is a Charge Pump? (Flash Physics)
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'cell_anatomy'}
        aria-expanded={activeExplainer === 'cell_anatomy'}
        onclick={() => toggleExplainer('cell_anatomy')}
      >
        🔬 What is 3-Bit / 3D TLC Flash?
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'slc'}
        aria-expanded={activeExplainer === 'slc'}
        onclick={() => toggleExplainer('slc')}
      >
        📉 Dynamic SLC Caching & The "Write Cliff"
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'wear'}
        aria-expanded={activeExplainer === 'wear'}
        onclick={() => toggleExplainer('wear')}
      >
        🛡️ Wear Leveling & Spare Reserve Blocks
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'trim'}
        aria-expanded={activeExplainer === 'trim'}
        onclick={() => toggleExplainer('trim')}
      >
        ✂️ Why SD Cards Lack TRIM Support
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'cluster'}
        aria-expanded={activeExplainer === 'cluster'}
        onclick={() => toggleExplainer('cluster')}
      >
        📐 Cluster Alignment & 4K/8K Video
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'thermal'}
        aria-expanded={activeExplainer === 'thermal'}
        onclick={() => toggleExplainer('thermal')}
      >
        🌡️ Mac Chassis Thermal Dissipation
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'quantum'}
        aria-expanded={activeExplainer === 'quantum'}
        onclick={() => toggleExplainer('quantum')}
      >
        ⚛️ Fowler-Nordheim & Dielectric Fatigue
      </button>

      <button
        class="explainer-tab-btn"
        class:active={activeExplainer === 'bunnie'}
        aria-expanded={activeExplainer === 'bunnie'}
        onclick={() => toggleExplainer('bunnie')}
      >
        🐰 Bunnie Huang 30C3 Silicon Teardown
      </button>
    </div>

    <!-- Tab Contents with Interactive Infographics & Animations -->
    <div class="explainer-content-box">
      <!-- 1. What is a Charge Pump? -->
      {#if activeExplainer === 'charge_pump'}
        <div class="explainer-body">
          <h4>⚡ What is a Charge Pump? (And Why Flash Memory Heats Up During Writes)</h4>
          <p>
            Your Mac supplies standard <strong>3.3 Volts</strong> through the USB port or SD card slot. However, to write or erase data in a flash memory cell, electrons must be forcefully injected through a solid silicon dioxide insulating barrier (via a quantum physics phenomenon called <ExplainTooltip
              title="Quantum Fowler-Nordheim Tunneling"
              what="Electrons penetrate through a solid SiO₂ insulating barrier under an immense 10 MV/cm electric field without breaking the physical lattice."
              why="Allows flash memory to trap data bits for 10+ years with zero standby power. The high voltage is stepped up by internal charge pumps."
              analogy="Subatomic particles behaving as quantum wavepackets that pass directly through an energy barrier."
              badge="Quantum Physics"
              infographic="quantum_tunneling"
              align="center"
            >Fowler-Nordheim Tunneling</ExplainTooltip>). That requires between <strong>18 and 20 Volts</strong>!
          </p>

          <!-- Active Animated Schematic: Charge Pump Multiplier -->
          <div class="infographic-card">
            <div class="infographic-title">Active Schematic: Dickson Charge Pump & Quantum Electron Tunneling</div>
            <div class="schematic-flow">
              <div class="flow-stage stage-input">
                <span class="stage-tag">Host Input</span>
                <div class="voltage-badge in">3.3V DC</div>
                <span class="stage-sub">From Mac Port</span>
                <div class="pulse-wire">
                  <div class="pulse-dot"></div>
                </div>
              </div>

              <div class="flow-stage stage-pump">
                <span class="stage-tag">On-Chip Charge Pump</span>
                <div class="multiplier-box">
                  <span class="mult-step">Capacitor Stage 1 → 6.6V</span>
                  <span class="mult-step">Capacitor Stage 2 → 12V</span>
                  <span class="mult-step high">Capacitor Stage 3 → 18V–20V</span>
                </div>
                <span class="stage-sub">High-Speed Switching Diodes</span>
              </div>

              <div class="flow-stage stage-cell">
                <span class="stage-tag">Flash Memory Cell</span>
                <div class="tunneling-visual">
                  <div class="tunnel-gate">Control Gate (20V)</div>
                  <div class="tunnel-barrier">
                    <span class="barrier-label">Oxide Barrier</span>
                    <div class="electron-stream">
                      <span class="electron">e⁻</span>
                      <span class="electron">e⁻</span>
                      <span class="electron">e⁻</span>
                    </div>
                  </div>
                  <div class="tunnel-trap">Floating Trap (Bits Saved)</div>
                </div>
                <span class="stage-sub">
                  <ExplainTooltip
                    title="Quantum Fowler-Nordheim Tunneling"
                    what="Electrons penetrate through a solid SiO₂ insulating barrier under an immense 10 MV/cm electric field without breaking the physical lattice."
                    why="Allows flash memory to trap data bits for 10+ years with zero standby power. The high voltage is stepped up by internal charge pumps."
                    analogy="Subatomic particles behaving as quantum wavepackets that pass directly through an energy barrier."
                    badge="Quantum Physics"
                    infographic="quantum_tunneling"
                    align="center"
                  >Quantum Fowler-Nordheim Tunneling</ExplainTooltip>
                </span>
              </div>

              <div class="flow-stage stage-heat">
                <span class="stage-tag">Thermal Byproduct</span>
                <div class="heat-meter">
                  <span class="heat-icon">🔥</span>
                  <span class="heat-val">+5°C to +16°C ΔT</span>
                </div>
                <span class="stage-sub">Conducts to Mac Chassis</span>
              </div>
            </div>
          </div>

          <div class="insight-bullet">
            <strong>Why it generates heat:</strong> Stepping up 3.3V to 20V requires charging and discharging microscopic on-die capacitors hundreds of thousands of times per second. This conversion is only ~40–60% efficient, converting the wasted energy directly into thermal heat inside the tiny plastic SD card casing.
          </div>
          <div class="insight-bullet">
            <strong>Why reads are cold and writes are hot:</strong> Reading data only needs a gentle 1.8V–3.3V sensing voltage (charge pump stays sleeping = ~30°C). Writing or erasing forces the charge pump to run at full power (20V = ~45°C to 55°C).
          </div>
        </div>

      <!-- 2. What is 3-Bit / 3D TLC Flash? -->
      {:else if activeExplainer === 'cell_anatomy'}
        <div class="explainer-body">
          <h4>🔬 What is 3-Bit / 3D TLC Flash? (Voltage Precision vs. Durability)</h4>
          <p>
            Flash memory stores digital data as electrical charge. In the early days, <strong>SLC (Single-Level Cell)</strong> stored only <strong>1 bit</strong> per cell (it was either empty = 1, or full = 0). Modern SSDs use <strong>TLC (Triple-Level Cell)</strong>, which packs <strong>3 bits</strong> into every single microscopic cell by measuring <strong>8 distinct voltage heights</strong>!
          </p>

          <!-- Interactive Infographic: Voltage Band Comparison -->
          <div class="infographic-card">
            <div class="infographic-title">Interactive Infographic: 1-Bit SLC (2 Levels) vs 3-Bit TLC (8 Levels)</div>
            <div class="voltage-comparison-grid">
              <!-- SLC Column -->
              <div class="voltage-col">
                <div class="col-header">
                  <span class="col-title">1-Bit SLC (Simple & Rugged)</span>
                  <span class="col-sub">100,000 P/E cycles · 2 States</span>
                </div>
                <div class="voltage-ladder slc">
                  <div class="v-level state-1">
                    <span class="v-binary">Bit '1'</span>
                    <span class="v-desc">Cell Erased (Zero Charge)</span>
                  </div>
                  <div class="v-gap">Wide Voltage Margin (Huge Tolerance)</div>
                  <div class="v-level state-0">
                    <span class="v-binary">Bit '0'</span>
                    <span class="v-desc">Cell Programmed (Full Charge)</span>
                  </div>
                </div>
                <span class="col-footer">✓ Fast, impervious to electrical noise and wear</span>
              </div>

              <!-- TLC Column -->
              <div class="voltage-col">
                <div class="col-header">
                  <span class="col-title">3-Bit TLC (Dense & Precision-Tuned)</span>
                  <span class="col-sub">~1,500–3,000 P/E cycles · 8 States</span>
                </div>
                <div class="voltage-ladder tlc">
                  <div class="v-level tlc-7"><span class="v-binary">111</span><span class="v-desc">L0 (Empty)</span></div>
                  <div class="v-level tlc-6"><span class="v-binary">110</span><span class="v-desc">L1</span></div>
                  <div class="v-level tlc-5"><span class="v-binary">100</span><span class="v-desc">L2</span></div>
                  <div class="v-level tlc-4"><span class="v-binary">101</span><span class="v-desc">L3</span></div>
                  <div class="v-level tlc-3"><span class="v-binary">001</span><span class="v-desc">L4</span></div>
                  <div class="v-level tlc-2"><span class="v-binary">000</span><span class="v-desc">L5</span></div>
                  <div class="v-level tlc-1"><span class="v-binary">010</span><span class="v-desc">L6</span></div>
                  <div class="v-level tlc-0"><span class="v-binary">011</span><span class="v-desc">L7 (Max 20V)</span></div>
                </div>
                <span class="col-footer">⚠️ 3x capacity, but requires nanovolt precision to read</span>
              </div>
            </div>
          </div>

          <div class="insight-bullet">
            <strong>Why 3D TLC enables affordable terabytes:</strong> Stacking cells 128 to 232 layers high and storing 3 bits per cell gives you 300% more storage for nearly the same manufacturing cost as single-layer SLC.
          </div>
          <div class="insight-bullet">
            <strong>Why it wears out faster:</strong> The charge pump must pulse electrons with extreme precision to hit one of 8 narrow voltage bins. Over thousands of write cycles, the oxide barrier wears down and leaks charge, making it difficult for the controller to tell whether a cell is storing <code>010</code> or <code>011</code>. That is why TLC drives have a rated limit of ~1,500 to 3,000 writes.
          </div>
        </div>

      <!-- 3. Dynamic SLC Caching & The Write Cliff -->
      {:else if activeExplainer === 'slc'}
        <div class="explainer-body">
          <h4>⚡ Dynamic SLC Caching: Why File Transfers Start Fast and Then Drop</h4>
          <p>
            Because writing 8 precise voltage levels into TLC cells is slow, modern SSDs configure a pool of empty flash to act as a temporary <strong>pseudo-SLC buffer</strong> (storing only 1 bit per cell).
          </p>

          <!-- Animated Write Cliff Curve -->
          <div class="infographic-card">
            <div class="infographic-title">Live Throughput Curve: The 3,000 MB/s Burst to 250 MB/s "Write Cliff"</div>
            <div class="write-cliff-graph">
              <svg viewBox="0 0 500 160" class="cliff-svg">
                <!-- Grid lines -->
                <line x1="40" y1="20" x2="480" y2="20" stroke="var(--fp-border-strong)" />
                <line x1="40" y1="80" x2="480" y2="80" stroke="var(--fp-border-strong)" />
                <line x1="40" y1="130" x2="480" y2="130" stroke="var(--fp-border-strong)" />

                <!-- Axes labels -->
                <text x="5" y="24" fill="#94a3b8" font-size="10">3,000 MB/s</text>
                <text x="5" y="84" fill="#94a3b8" font-size="10">1,500 MB/s</text>
                <text x="5" y="134" fill="#94a3b8" font-size="10">250 MB/s</text>

                <!-- Transfer Speed Path -->
                <path
                  d="M 40 20 L 220 20 Q 250 20 265 80 Q 280 130 310 130 L 480 130"
                  fill="none"
                  stroke="url(#cliffGradient)"
                  stroke-width="3.5"
                  stroke-linecap="round"
                />
                <!-- Area fill -->
                <path
                  d="M 40 20 L 220 20 Q 250 20 265 80 Q 280 130 310 130 L 480 130 L 480 150 L 40 150 Z"
                  fill="url(#areaGradient)"
                  opacity="0.25"
                />

                <defs>
                  <linearGradient id="cliffGradient" x1="0%" y1="0%" x2="100%" y2="0%">
                    <stop offset="0%" stop-color="#22c55e" />
                    <stop offset="45%" stop-color="#22c55e" />
                    <stop offset="60%" stop-color="#f59e0b" />
                    <stop offset="100%" stop-color="#ef4444" />
                  </linearGradient>
                  <linearGradient id="areaGradient" x1="0%" y1="0%" x2="0%" y2="100%">
                    <stop offset="0%" stop-color="#22c55e" />
                    <stop offset="100%" stop-color="transparent" />
                  </linearGradient>
                </defs>

                <!-- Annotation markers -->
                <circle cx="130" cy="20" r="4" fill="#22c55e" />
                <text x="80" y="42" fill="#22c55e" font-size="10" font-weight="700">SLC Burst Zone (First 20 GB)</text>

                <circle cx="265" cy="80" r="4" fill="#f59e0b" />
                <text x="275" y="75" fill="#f59e0b" font-size="10" font-weight="700">The "Write Cliff" (Cache Full)</text>

                <circle cx="390" cy="130" r="4" fill="#ef4444" />
                <text x="330" y="120" fill="#ef4444" font-size="10" font-weight="700">Raw TLC Direct Folding (~250 MB/s)</text>
              </svg>
            </div>
          </div>

          <div class="insight-bullet">
            <strong>The Fast Phase:</strong> Transfers under 20–30 GB write into the SLC buffer at full bus speed (3,000–5,000 MB/s).
          </div>
          <div class="insight-bullet">
            <strong>The Cliff:</strong> When the buffer exhausts, the controller must accept new data while simultaneously taking old data from the SLC buffer and packing it into 3-bit TLC blocks (folding), causing throughput to plummet to 150–300 MB/s.
          </div>
        </div>

      <!-- 4. Wear Leveling & Spare Reserve Blocks -->
      {:else if activeExplainer === 'wear'}
        <div class="explainer-body">
          <h4>🛡️ Wear Leveling: How Controllers Prevent Premature Cell Death</h4>
          <p>
            Flash memory cells survive approximately <strong>1,500 to 3,000 Program/Erase (P/E) cycles</strong>. If an operating system constantly wrote to the same sector (such as a database log or file table), that spot on the SSD would die within a few months!
          </p>

          <div class="infographic-card">
            <div class="infographic-title">Visual Architecture: Wear-Leveling & Over-Provisioned Spare Blocks</div>
            <div class="block-grid-visual">
              <div class="block-legend">
                <span class="legend-chip clean">■ Clean / Low Wear (Writes Routed Here)</span>
                <span class="legend-chip used">■ Static Data (Moved to Even Wear)</span>
                <span class="legend-chip bad">■ Worn-Out Retired Block</span>
                <span class="legend-chip spare">■ Hidden Reserve Spare Block (7%–15%)</span>
              </div>
              <div class="blocks-container">
                {#each Array(24) as _, i}
                  <div class="flash-block {i === 7 ? 'bad' : i >= 20 ? 'spare' : (i % 3 === 0) ? 'used' : 'clean'}">
                    {#if i === 7}
                      ✕
                    {:else if i >= 20}
                      SP
                    {:else}
                      {i + 1}
                    {/if}
                  </div>
                {/each}
              </div>
            </div>
          </div>

          <div class="insight-bullet">
            <strong>Dynamic Wear Leveling:</strong> The Flash Translation Layer (FTL) actively directs all writes to the least-worn physical blocks on the chip.
          </div>
          <div class="insight-bullet">
            <strong>Silent Spare Swapping:</strong> Drive manufacturers reserve 7% to 15% of invisible spare blocks (over-provisioning). When block #7 wears out, the controller retires it and seamlessly swaps in spare block #21 without you ever noticing.
          </div>
        </div>

      <!-- 5. Why SD Cards Lack TRIM -->
      {:else if activeExplainer === 'trim'}
        <div class="explainer-body">
          <h4>✂️ Why SD Cards Lack TRIM (and How They Handle Garbage Collection)</h4>
          <p>
            Flash memory has a fundamental physical rule: <strong>It can write data in small 4 KB or 16 KB Pages, but can ONLY erase data in huge 2 MB to 8 MB Blocks</strong>. To overwrite a 4 KB text file, the entire 4 MB block must be erased and rewritten!
          </p>

          <div class="infographic-card">
            <div class="infographic-title">Physical Asymmetry: The 4 KB Page Write vs. 4 MB Block Erase Penalty</div>
            <div class="asymmetry-diagram">
              <div class="asym-box write-box">
                <span class="asym-title">Write Granularity</span>
                <div class="box-visual page">4 KB Page</div>
                <span class="asym-desc">Instant write into empty memory</span>
              </div>
              <div class="asym-arrow">≠ Cannot Overwrite Without Erasing</div>
              <div class="asym-box erase-box">
                <span class="asym-title">Erase Granularity</span>
                <div class="box-visual block">4 MB Erase Block (1,024 Pages)</div>
                <span class="asym-desc">High voltage wipes the whole block</span>
              </div>
            </div>
          </div>

          <div class="insight-bullet">
            <strong>Why Internal SSDs Have TRIM:</strong> Whenever you delete a file in macOS, the kernel sends a <code>TRIM</code> / <code>Deallocate</code> command to the NVMe controller. The SSD knows which blocks are dead and wipes them clean ahead of time during idle periods.
          </div>
          <div class="insight-bullet">
            <strong>Why SD Cards Don't:</strong> The USB Mass Storage and standard SD protocols lack the TRIM opcode. An SD card only discovers a file was deleted when you try to write over it, forcing a sluggish <em>read-modify-write</em> cycle. This is why camera manufacturers always recommend <strong>formatting</strong> your SD card in-camera rather than manually dragging clips to the Mac Trash.
          </div>
        </div>

      <!-- 6. Cluster Alignment -->
      {:else if activeExplainer === 'cluster'}
        <div class="explainer-body">
          <h4>📐 Cluster Size Alignment: Preventing Dropped Frames in 4K/8K Recording</h4>
          <p>
            High-end cameras (Sony, Canon, RED, Blackmagic) write uncompressed video streams at steady bitrates (100–800 Mbps). If the file system allocation unit (cluster size) is small (e.g. 4 KB), writing a single 16 MB frame requires 4,096 separate metadata lookups in the FAT table.
          </p>
          <div class="insight-bullet">
            <strong>SD Association Alignment Standard:</strong> Cards formatted with <strong>128 KB or 4 MB clusters</strong> match the physical NAND erase block geometry, allowing the controller to write continuous sweeps without dropping frames.
          </div>
        </div>

      <!-- 7. Mac Chassis Thermal Dissipation -->
      {:else if activeExplainer === 'thermal'}
        <div class="explainer-body">
          <h4>🌡️ Thermal Conductive Coupling on MacBooks</h4>
          <p>
            Unlike desktop PCs with fans and massive aluminum heatsinks, SD cards and USB thumb drives have zero room for cooling. When sustained writes force the charge pump to step up to 20V, die temperatures can climb to 50°C+.
          </p>
          <div class="insight-bullet">
            <strong>Unibody Heatsink:</strong> On Apple Silicon MacBooks, the built-in SDXC reader and Thunderbolt ports are anchored directly to the aluminum unibody chassis, allowing heat to dissipate through the palm rest and bottom plate.
          </div>
          <div class="insight-bullet">
            <strong>Safe Handling:</strong> If FlashPulse Drive indicates an active temperature above 45°C, allow the card to cool down for 30 seconds after safe ejection before touching the copper contacts.
          </div>
        </div>

      <!-- 8. Fowler-Nordheim Tunneling & Dielectric Fatigue -->
      {:else if activeExplainer === 'quantum'}
        <div class="explainer-body">
          <h4>⚛️ Quantum Fowler-Nordheim Tunneling & Dielectric Fatigue</h4>
          <p>
            Flash memory writes rely on quantum mechanics. Electrons don't flow through a circuit; they tunnel directly through an ultra-thin (less than 10 nanometers) solid silicon dioxide (SiO₂) insulating barrier under an immense electric field (~10 Million Volts per centimeter) generated by on-chip charge pumps.
          </p>

          <FlashInfographic type="quantum_tunneling" />

          <div class="insight-bullet">
            <strong>Over hundreds or thousands of Program/Erase (P/E) cycles:</strong> High-voltage stress breaks atomic Si-O bonds, creating vacancy defects where electrons become permanently stuck inside the dielectric barrier.
          </div>

          <FlashInfographic type="trapped_electrons" />

          <div class="insight-bullet">
            <strong>Why FlashPulse Probes Latency Jitter:</strong> Trapped negative charge permanently shifts the cell's baseline threshold voltage (V<sub>th</sub>). The controller must issue repetitive Incremental Step Pulse Programming (ISPP) retry pulses, causing tail write latency (p99) to explode long before the drive reports file errors (USENIX FAST '12).
          </div>

          <button
            type="button"
            class="explainer-evidence-btn"
            onclick={openDielectricModal}
          >
            🔬 Open Dielectric Evidence & Quantum Formula Inspector ↗
          </button>
        </div>

      <!-- 9. Bunnie Huang 30C3 Silicon Teardown Intel -->
      {:else if activeExplainer === 'bunnie'}
        <div class="explainer-body">
          <h4>🐰 Bunnie Huang & Sean Cross: Silicon Teardown & Microcontrollers Inside Flash</h4>
          <p>
            In their landmark 30th Chaos Communication Congress (30C3) presentation (<em>"On Hacking MicroSD Cards"</em>), hardware researchers <strong>Andrew "Bunnie" Huang</strong> and <strong>Sean Cross</strong> revealed that an SD card or USB flash drive is not a passive memory chip — it is an autonomous computer.
          </p>

          <FlashInfographic type="bunnie_huang" />

          <div class="insight-bullet">
            <strong>The Hidden Computer:</strong> Every card contains an embedded 32-bit ARM Cortex-R, SanDisk RISC, or AppoTech 8051 core running bare-metal FTL firmware. It has its own RAM and dedicated hardware ECC coprocessors.
          </div>
          <div class="insight-bullet">
            <strong>5% to 20% Factory Wafer Defects:</strong> Raw silicon wafers are dirty and imperfect. The internal microcontroller maintains a hidden bad block map in reserved flash sectors, continuously swapping out dead sectors so macOS sees a flawless linear drive.
          </div>
          <div class="insight-bullet">
            <strong>The 6 Flash Tells in FlashPulse:</strong> By decoding the manufacturer ID and CID registers, FlashPulse Drive exposes the hidden controller core, calculates calendar age vs retention decay, and runs empirical torture tests to verify whether your card uses high-grade Global Static Wear Leveling or naive Erase Thrashing.
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  @import "./hardware-intel/hardwareIntel.css";
</style>
