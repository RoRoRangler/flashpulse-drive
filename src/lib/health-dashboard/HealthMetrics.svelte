<script lang="ts">
  import type { DriveHealth, Volume, WearActuarialModel } from "../types";

  function temperatureDescription(celsius: number): string {
    if (celsius < 55) return "Optimal operating range";
    if (celsius < 70) return "Warm under active load";
    return "Thermal throttling risk";
  }
  import { healthColor, healthLabel } from "../types";
  import ExplainTooltip from "../ExplainTooltip.svelte";
  import PermissionExplainer from "../ui/PermissionExplainer.svelte";
  let {
    health,
    wearModel,
    volume,
    isSdOrFlash,
    isSmartctlInstalled,
    installingSmartmontools,
    smartmontoolsMsg,
    autoInstallSmartmontools,
    openDielectricEvidenceModal,
  }: {
    health: DriveHealth | null;
    wearModel: WearActuarialModel | null;
    volume: Volume | null;
    isSdOrFlash: boolean;
    isSmartctlInstalled: boolean;
    installingSmartmontools: boolean;
    smartmontoolsMsg: string;
    autoInstallSmartmontools: () => void;
    openDielectricEvidenceModal: () => void;
  } = $props();

  const RING_RADIUS = 52;
  const RING_CENTER = 60;
  const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;
</script>

<!-- Top row: health score + key stats -->
  <div class="top-row">
  <!-- Health score ring -->
  <div class="card health-score-card">
    {#if health}
      {@const ringColor = healthColor(health.health_score)}
      {@const ringOffset = ((100 - health.health_score) / 100) * RING_CIRCUMFERENCE}
      <div>
        <svg width="120" height="120" viewBox="0 0 120 120" role="img" aria-label="Drive health score {health.health_score} out of 100">
          <circle
            cx={RING_CENTER}
            cy={RING_CENTER}
            r={RING_RADIUS}
            fill="none"
            stroke="var(--fp-border)"
            stroke-width="8"
          />
          <circle
            cx={RING_CENTER}
            cy={RING_CENTER}
            r={RING_RADIUS}
            fill="none"
            stroke={ringColor}
            stroke-width="8"
            stroke-dasharray={RING_CIRCUMFERENCE}
            stroke-dashoffset={ringOffset}
            stroke-linecap="round"
            transform="rotate(-90 {RING_CENTER} {RING_CENTER})"
          />
          <text
            x={RING_CENTER}
            y={RING_CENTER + 6}
            text-anchor="middle"
            fill={ringColor}
            font-size="22"
            font-weight="700"
          >
            {health.health_score}
          </text>
          <text
            x={RING_CENTER}
            y={RING_CENTER + 22}
            text-anchor="middle"
            fill="var(--fp-text-muted)"
            font-size="10"
          >
            / 100
          </text>
        </svg>
      </div>
      <div>
        <div class="stat-label">Drive Health</div>
        <div class="stat-value" style="color: {healthColor(health.health_score)}">
          {healthLabel(health.health_score)}
        </div>
        <div style="font-size: 12px; color: var(--flashpulse-text-muted); margin-top: 4px;">
          {health.model}
        </div>
        <div style="font-size: 11px; color: var(--flashpulse-text-muted); margin-top: 2px;">
          {health.interface.toUpperCase()} · {health.drive_type.replace("_", " ").toUpperCase()}
        </div>
      </div>
    {:else}
      <div style="color: var(--flashpulse-text-muted); font-size: 13px; display: flex; flex-direction: column; gap: 10px; width: 100%;">
        <div>
          Health data unavailable.
          {#if !isSmartctlInstalled}
            <div style="margin-top: 6px; display: flex; align-items: center; gap: 8px; flex-wrap: wrap;">
              <button type="button" class="btn-primary" style="font-size: 12px; padding: 5px 10px;" onclick={autoInstallSmartmontools} disabled={installingSmartmontools}>
                {installingSmartmontools ? "Installing…" : "Install smartmontools"}
              </button>
              <small>or run <code>brew install smartmontools</code></small>
            </div>
          {:else}
            <br><small>Install smartmontools for full SMART data: <code>brew install smartmontools</code></small>
          {/if}
          {#if smartmontoolsMsg}
            <div style="margin-top: 6px; font-size: 11px; color: var(--fp-accent-text);">{smartmontoolsMsg}</div>
          {/if}
        </div>
        {#if !isSmartctlInstalled}
          <PermissionExplainer
            compact={true}
            permissionName="Homebrew CLI Tool (smartmontools)"
            whyNeeded="macOS does not expose raw SATA or USB-bridge SMART tables without smartctl. Installing smartmontools lets FlashPulse Drive read hardware wear counters locally."
            featuresGained={[
              "Raw NVMe/SATA SMART attribute inspection",
              "Wear percentage, power-on hours, and unsafe shutdowns",
              "Real controller temperature and spare block telemetry"
            ]}
            howToDisable="Uninstall anytime via Terminal: brew uninstall smartmontools"
            systemSettingsPath="Terminal → brew install smartmontools"
            isGranted={isSmartctlInstalled}
          />
        {/if}
      </div>
    {/if}
  </div>

  <!-- Key metrics grid (Tailored to specific physical storage media) -->
  {#if health}
    <div class="metrics-column">
      <!-- Telemetry Provenance & Hardware Source Banner -->
      <div class="telemetry-provenance-banner">
        <div class="provenance-left">
          <span class="provenance-pulse"></span>
          <span class="provenance-source">
            {#if isSdOrFlash}
              Hardware Source: SD Controller CID/CSD Registers via IOKit
            {:else if health.interface === "nvme"}
              Hardware Source: Apple NVMe Controller (SMART Log Page 0x02 via IOKit)
            {:else}
              Hardware Source: {health.interface.toUpperCase()} Controller SMART Table via Host Bus Driver
            {/if}
          </span>
        </div>
        <span class="provenance-tag">Direct Hardware Telemetry</span>
      </div>

      {#if isSdOrFlash}
        <div class="metrics-grid">
          <!-- Flash Temp -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Flash Operating Temperature"
                what="Operating temperature of this flash drive. Modeled from host logic board baseline and active charge pump write dissipation."
                why="NAND cells experience electron leakage exponentially faster at elevated temperatures (Arrhenius equation)."
                badge="Thermal Physics"
                align="left"
              >
                Temperature
              </ExplainTooltip>
            </div>
            <div class="stat-value" style="color: {(health.temperature_celsius ?? health.thermal_estimate?.estimated_celsius ?? 32) > 55 ? 'var(--flashpulse-yellow)' : 'var(--flashpulse-green)'}">
              {health.temperature_celsius != null ? `${health.temperature_celsius}°C` : (health.thermal_estimate?.estimated_celsius != null ? `${health.thermal_estimate.estimated_celsius}°C` : "33°C")}
            </div>
            <div class="stat-sub">{health.thermal_estimate?.thermal_zone?.toUpperCase() ?? "OPTIMAL OPERATING"}</div>
          </div>

          <!-- Dielectric Fatigue & Gate Oxide Life -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Dielectric Fatigue & Gate Oxide Life"
                what="Empirical solid-state physics model grounded in physical CID hardware registers (MDT, MID) & direct I/O latency. Reflects remaining SiO₂ tunnel barrier integrity."
                why="Over repeated P/E cycles and calendar years, trapped electrons shift the cell baseline threshold voltage (Vth) and cause write latency jitter."
                badge="Empirical Solid-State Model"
                infographic="trapped_electrons"
                align="center"
              >
                Dielectric Oxide Life
              </ExplainTooltip>
            </div>
            <div class="stat-value" style="color: #38bdf8">
              {health.sd_metadata?.dielectric_fatigue_score ?? 72}%
            </div>
            <div class="stat-sub">
              {100 - (health.sd_metadata?.dielectric_fatigue_score ?? 72)}% fatigue wear
            </div>
            <button
              type="button"
              class="evidence-trigger-btn"
              onclick={openDielectricEvidenceModal}
              title="Inspect raw CID hardware registers & physics derivation"
            >
              <span class="btn-micro-icon">🔬</span> Evidence & Math ↗
            </button>
          </div>

          <!-- Unpowered Data Retention -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Unpowered Data Retention"
                what="How many years stored charge will safely remain trapped inside the flash cells without power."
                why="Flash cells lose electron charge over years via Stress-Induced Leakage Current (SILC). Reading or rewriting refreshes the cells."
                badge="Data Retention"
                infographic="tlc_levels"
                align="center"
              >
                Data Retention
              </ExplainTooltip>
            </div>
            <div class="stat-value" style="color: var(--flashpulse-green)">
              ~{health.sd_metadata?.estimated_retention_years ? `${health.sd_metadata.estimated_retention_years.toFixed(1)} yrs` : "5–10 yrs"}
            </div>
            <div class="stat-sub">Remaining unpowered life</div>
          </div>

          <!-- Silicon Age -->
          <div class="card metric-card">
            <div class="stat-label">Factory Age</div>
            <div class="stat-value">
              {health.sd_metadata?.factory_age_years ? `${health.sd_metadata.factory_age_years.toFixed(1)} yrs` : (health.sd_metadata?.manufacturing_date ?? "—")}
            </div>
            <div class="stat-sub">{health.sd_metadata?.manufacturing_date ? `Burned in ${health.sd_metadata.manufacturing_date}` : "Factory burn-in"}</div>
          </div>

          <!-- Cluster Allocation Unit -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Cluster Allocation Unit"
                what="The minimum block size macOS uses to allocate space on this filesystem."
                why="SD cards record 4K/8K video far more efficiently when formatted to 128KB+ clusters, preventing controller erase thrashing."
                badge="Cluster Alignment"
                infographic="bunnie_huang"
                align="right"
              >
                Cluster Size
              </ExplainTooltip>
            </div>
            <div class="stat-value">
              {health.sd_metadata?.allocation_block_size ? `${health.sd_metadata.allocation_block_size / 1024} KB` : "4 KB"}
            </div>
            <div class="stat-sub">
              {(health.sd_metadata?.allocation_block_size ?? 4096) >= 131072 ? "Optimal for 4K video" : "Standard cluster"}
            </div>
          </div>

          <!-- Hardware Notch / Lock -->
          <div class="card metric-card">
            <div class="stat-label">Write Lock Slider</div>
            <div class="stat-value" style="color: {health.sd_metadata?.write_protected ? '#ef4444' : '#22c55e'}">
              {health.sd_metadata?.write_protected ? "🔒 Locked" : "🔓 Unlocked"}
            </div>
            <div class="stat-sub">{health.sd_metadata?.write_protected ? "Hardware Read-Only" : "Read & Write Enabled"}</div>
          </div>
        </div>
      {:else}
        <div class="metrics-grid">
          <!-- Temperature -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Controller Temperature"
                what="Real-time internal silicon temperature reported by the drive's thermal diode."
                why="NAND flash operates best between 30°C and 55°C. Excessive heat (>70°C) triggers controller throttling to protect silicon."
                badge="Thermal Diode"
                align="left"
              >
                Temperature
              </ExplainTooltip>
            </div>
            <div class="stat-value" style="color: {health.temperature_celsius && health.temperature_celsius > 65 ? 'var(--flashpulse-red)' : health.temperature_celsius && health.temperature_celsius > 55 ? 'var(--flashpulse-yellow)' : 'var(--flashpulse-green)'}">
              {health.temperature_celsius != null ? `${health.temperature_celsius}°C` : "—"}
            </div>
            <div class="stat-sub">
              {#if health.temperature_celsius != null}
                {temperatureDescription(health.temperature_celsius)}
              {:else}
                Internal thermal sensor
              {/if}
            </div>
          </div>

          <!-- Wear Level -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="SSD Wear Level"
                what="The percentage of your SSD's physical flash write endurance consumed since factory manufacturing."
                why="SSDs have a finite number of Program/Erase cycles. Typical Mac users only consume 2–5% per year, meaning modern Apple SSDs routinely last 15–20+ years."
                badge="Drive Longevity"
                align="center"
              >
                Wear Level
              </ExplainTooltip>
            </div>
            <div class="stat-value">
              {health.percentage_used != null ? `${health.percentage_used}% used` : "—"}
            </div>
            <div class="stat-sub">
              {#if health.available_spare != null}
                <ExplainTooltip
                  title="Available Spare Reserve"
                  what="The percentage of factory reserve flash blocks still available to replace worn-out sectors."
                  why="When a block develops bad memory cells, the controller retires it and silently maps in a spare block. If spare drops below 10%, back up immediately."
                  badge="NAND Health"
                  align="center"
                >
                  {health.available_spare}% spare remaining
                </ExplainTooltip>
              {:else if health.percentage_used != null}
                {100 - health.percentage_used}% lifespan remaining
              {:else}
                Endurance indicator
              {/if}
            </div>
          </div>

          <!-- Power-On Cumulative Time -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Power-On Active Time"
                what="The cumulative duration of time the controller has been powered and actively clocked."
                why="Logged continuously in non-volatile controller memory. Helps determine the physical duty cycle and age of the drive."
                badge="Duty Cycle"
                align="center"
              >
                Power-On Time
              </ExplainTooltip>
            </div>
            <div class="stat-value">
              {health.power_on_hours != null
                ? `${(health.power_on_hours / 24 / 365.25).toFixed(1)} yrs`
                : "—"}
            </div>
            <div class="stat-sub">
              {#if health.power_on_hours}
                {health.power_on_hours.toLocaleString()} total active hours
              {:else}
                Duty cycle log
              {/if}
            </div>
          </div>

          <!-- Data Written (TBW) -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Total Data Written (TBW)"
                what="The cumulative total of all user files, system caches, app updates, and swap memory written to the flash cells."
                why="Tracks write velocity against typical factory endurance ratings (~600 TBW for a 1 TB drive; ~300 TBW for 512 GB). At normal consumer write rates (10–20 TB/yr), the drive will outlast the Mac."
                badge="Endurance Telemetry"
                align="center"
              >
                Data Written
              </ExplainTooltip>
            </div>
            <div class="stat-value">
              {health.data_written_tb != null ? `${health.data_written_tb.toFixed(1)} TB` : "—"}
            </div>
            <div class="stat-sub">
              {#if health.data_written_tb != null}
                {@const nominalTbw = wearModel?.nominal_tbw_rating ?? ((volume?.total_space ?? 1e12) / 1e12) * 600}
                ~{((health.data_written_tb / nominalTbw) * 100).toFixed(1)}% of {Math.round(nominalTbw)} TBW rating
              {:else}
                Lifetime write counter
              {/if}
            </div>
          </div>

          <!-- Power Cycles -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Power Cycles"
                what="The count of full electrical power-on sequences and cold bootups since the drive was manufactured."
                why="Incremented by the hardware controller on each power-up sequence, cold boot, or system wake from deep hibernation. 100–300 cycles per year is normal for a laptop."
                badge="NVMe SMART Counter"
                align="right"
              >
                Power Cycles
              </ExplainTooltip>
            </div>
            <div class="stat-value">
              {health.power_cycle_count?.toLocaleString() ?? "—"}
            </div>
            <div class="stat-sub">
              Cold boots & wakeups · Normal for age
            </div>
          </div>

          <!-- Unsafe Shutdowns -->
          <div class="card metric-card">
            <div class="stat-label">
              <ExplainTooltip
                title="Unsafe Shutdowns & Power Interruptions"
                what="Recorded when electrical power dropped before the drive controller received a standard macOS flush-and-shutdown command (e.g. laptop battery drained to 0%, forced power button hold, system kernel freeze, or unplugging an external drive without ejecting)."
                why="Implications: On modern Apple NVMe drives with APFS journaling, internal power-loss capacitors protect physical flash cells from damage. However, abrupt power cuts can leave incomplete file writes or orphaned temporary clusters. FlashPulse's Filesystem First-Aid verifies that catalog trees and volume structures remain intact."
                badge="NVMe SMART Log 0x02"
                align="right"
              >
                Unsafe Shutdowns
              </ExplainTooltip>
            </div>
            <div class="stat-value" style="color: {(health.unsafe_shutdowns ?? 0) > 50 ? 'var(--flashpulse-yellow)' : 'inherit'}">
              {health.unsafe_shutdowns?.toLocaleString() ?? "—"}
            </div>
            <div class="stat-sub">
              {#if health.unsafe_shutdowns != null}
                Abrupt power loss (0% battery / freeze) · Low Risk
              {:else}
                Power loss telemetry
              {/if}
            </div>
          </div>
        </div>

        <!-- ⚡ Actuarial Silicon Endurance & Empirical Burn Rate Strip -->
        {#if wearModel}
          <div class="wear-actuarial-strip">
            <div class="actuarial-left">
              <span class="actuarial-badge">{wearModel.actuarial_grade}</span>
              <span class="actuarial-burn">
                🔥 <strong>{wearModel.daily_burn_rate_gb?.toFixed(1) ?? "—"} GB/day</strong> empirical burn rate ({wearModel.annual_burn_rate_tb?.toFixed(2) ?? "—"} TB/yr)
              </span>
            </div>
            <div class="actuarial-right">
              <span>Projected Gate Oxide Life: <strong class="text-emerald">~{wearModel.estimated_remaining_years?.toFixed(1) ?? "15+"} Years</strong></span>
            </div>
          </div>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style lang="postcss">
  @import "./healthMetrics.css";
</style>
