<script lang="ts">
  import { capabilities } from "./capabilities";
  import { invoke } from "@tauri-apps/api/core";
  import type { AdvisorTelemetryEntry, Volume, JevStatus, JevDriveTelemetry, JevTriageVerdict, DriveHealth } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

  import { PROVIDER_OPTIONS, type ProviderId, isValidProviderId, formatJson, confidencePercent, sourceIcon } from "./jev-modal/helpers";

  let {
    isOpen = $bindable(false),
    volume: activeVolume = null,
    initialTab = "setup",
  }: {
    isOpen: boolean;
    volume?: Volume | null;
    initialTab?: "setup" | "telemetry";
  } = $props();

  let activeTab = $state<"setup" | "telemetry">("setup");
  let entries = $state<AdvisorTelemetryEntry[]>([]);
  let logMessage = $state("");
  async function refreshLog() {
    logMessage = "";
    try {
      entries = await invoke<AdvisorTelemetryEntry[]>("get_advisor_telemetry_log");
    } catch (err) {
      logMessage = String(err);
    }
  }
  async function clearLog() {
    try {
      await invoke("clear_advisor_telemetry_log");
      logMessage = "";
      await refreshLog();
    } catch (err) {
      logMessage = String(err);
    }
  }
  async function copyJson(value: unknown) {
    try {
      await navigator.clipboard.writeText(formatJson(value));
      logMessage = "JSON copied.";
    } catch (err) {
      logMessage = String(err);
    }
  }

  let jevStatus = $state<JevStatus | null>(null);
  let selectedProvider = $state<ProviderId>("typesafe");
  let customEndpoint = $state("");
  let apiKeyInput = $state("");
  let showKey = $state(false);
  let isSaving = $state(false);
  let isRemoving = $state(false);
  let isEvaluating = $state(false);
  let feedbackMessage = $state<string | null>(null);
  let feedbackType = $state<"success" | "error" | "info">("info");
  let verdict = $state<JevTriageVerdict | null>(null);
  let evaluatedVolumeName = $state<string | null>(null);

  const activePreset = $derived(
    PROVIDER_OPTIONS.find((p) => p.id === selectedProvider) ?? PROVIDER_OPTIONS[0]
  );

  const resolvedTargetEndpoint = $derived(
    customEndpoint.trim() || activePreset.defaultEndpoint || "https://..."
  );

  const isOfflineOnly = $derived(
    !$capabilities?.supports_byok_network || (jevStatus?.is_offline_only ?? !jevStatus?.has_key)
  );

  async function loadStatus() {
    try {
      const res = await invoke<JevStatus>("get_jev_status");
      jevStatus = res;
      if (isValidProviderId(res.provider_id)) {
        selectedProvider = res.provider_id;
        const preset = PROVIDER_OPTIONS.find((p) => p.id === res.provider_id);
        const savedEp = res.endpoint_url || res.endpoint || "";
        if (preset?.requiresCustomEndpoint) {
          customEndpoint = savedEp;
        } else if (preset && savedEp && savedEp !== preset.defaultEndpoint) {
          customEndpoint = savedEp;
        } else {
          customEndpoint = "";
        }
      }
    } catch (err: unknown) {
      console.error("Failed to load JEV status:", err);
    }
  }

  $effect(() => {
    if (isOpen) {
      activeTab = initialTab;
      logMessage = "";
      void refreshLog();
      loadStatus();
      feedbackMessage = null;
    }
  });

  function selectProvider(id: ProviderId) {
    selectedProvider = id;
    feedbackMessage = null;
    const preset = PROVIDER_OPTIONS.find((p) => p.id === id);
    if (preset && !preset.requiresCustomEndpoint) {
      if (jevStatus?.provider_id === id && jevStatus.endpoint_url && jevStatus.endpoint_url !== preset.defaultEndpoint) {
        customEndpoint = jevStatus.endpoint_url;
      } else {
        customEndpoint = "";
      }
    } else if (preset?.requiresCustomEndpoint) {
      if (jevStatus?.provider_id === id && (jevStatus.endpoint_url || jevStatus.endpoint)) {
        customEndpoint = jevStatus.endpoint_url || jevStatus.endpoint;
      } else if (!customEndpoint.startsWith("https://")) {
        customEndpoint = "";
      }
    }
  }

  async function handleSaveKey() {
    const trimmedKey = apiKeyInput.trim();
    if (!trimmedKey) {
      feedbackMessage = `Please paste a valid ${activePreset.shortName} API key before saving.`;
      feedbackType = "error";
      return;
    }

    const trimmedEndpoint = customEndpoint.trim();
    if (activePreset.requiresCustomEndpoint && !trimmedEndpoint) {
      feedbackMessage = `Please enter an https:// endpoint URL for ${activePreset.name}.`;
      feedbackType = "error";
      return;
    }
    if (trimmedEndpoint && !trimmedEndpoint.startsWith("https://")) {
      feedbackMessage = "Endpoint URL must start with https:// for secure telemetry transport.";
      feedbackType = "error";
      return;
    }

    isSaving = true;
    feedbackMessage = null;
    try {
      const res = await invoke<JevStatus>("save_jev_key", {
        key: trimmedKey,
        providerId: selectedProvider,
        endpointUrl: trimmedEndpoint || null,
      });
      jevStatus = res;
      apiKeyInput = "";
      feedbackMessage = `${res.provider_name || activePreset.name} key stored in macOS Keychain. Local silicon heuristics stand ready as offline fallback.`;
      feedbackType = "success";
    } catch (err: unknown) {
      feedbackMessage = typeof err === "string" ? err : "Failed to store key in Keychain.";
      feedbackType = "error";
    } finally {
      isSaving = false;
    }
  }

  async function handleRemoveKey() {
    isRemoving = true;
    feedbackMessage = null;
    try {
      await invoke("remove_jev_key");
      await loadStatus();
      feedbackMessage = "API key removed from macOS Keychain. FlashPulse Drive is back in 100% offline local heuristics mode.";
      feedbackType = "info";
      apiKeyInput = "";
    } catch (err: unknown) {
      feedbackMessage = typeof err === "string" ? err : "Failed to remove key.";
      feedbackType = "error";
    } finally {
      isRemoving = false;
    }
  }

  async function handleTestActiveDrive() {
    isEvaluating = true;
    feedbackMessage = null;

    try {
      let wearPct: number | null = null;
      let tempC: number | null = null;
      const drive = activeVolume;

      if (drive) {
        evaluatedVolumeName = drive.name || drive.mount_point;
        try {
          const health = await invoke<DriveHealth>("get_drive_health", {
            device: drive.device_name || drive.mount_point,
          });
          if (health) {
            wearPct = health.percentage_used ?? null;
            tempC = health.temperature_celsius ?? null;
          }
        } catch {
          // Non-fatal: heuristics use drive geometry and filesystem defaults
        }

        const telemetry: JevDriveTelemetry = {
          volume_name: drive.name || "Mounted Storage Media",
          filesystem: drive.file_system || "exFAT",
          total_bytes: drive.total_space || 0,
          used_bytes: drive.used_space || 0,
          allocation_block_size: drive.allocation_block_size ?? null,
          temperature_c: tempC,
          wear_percentage: wearPct,
          read_errors: null,
          is_removable: drive.is_removable,
        };

        verdict = await invoke<JevTriageVerdict>("evaluate_drive_with_jev", { telemetry });
      } else {
        evaluatedVolumeName = "Demonstration Flash Profile (256 GB)";
        const sampleTelemetry: JevDriveTelemetry = {
          volume_name: "FLASH_SAMPLE_256G",
          filesystem: "exFAT",
          total_bytes: 256_000_000_000,
          used_bytes: 64_000_000_000,
          allocation_block_size: 4096,
          temperature_c: 34.0,
          wear_percentage: 4.5,
          read_errors: 0,
          is_removable: true,
        };
        verdict = await invoke<JevTriageVerdict>("evaluate_drive_with_jev", { telemetry: sampleTelemetry });
      }
    } catch (err: unknown) {
      feedbackMessage = typeof err === "string" ? err : "Evaluation failed.";
      feedbackType = "error";
    } finally {
      await refreshLog();
      isEvaluating = false;
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (isOpen && e.key === "Escape") {
      e.preventDefault();
      isOpen = false;
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
  <div class="modal-backdrop">
    <button
      type="button"
      class="backdrop-scrim"
      aria-label="Close Decision Engine modal"
      onclick={() => (isOpen = false)}
    ></button>

    <div
      class="modal-window"
      role="dialog"
      aria-modal="true"
      aria-labelledby="jev-modal-title"
      tabindex="-1"
    >
      <!-- Modal Header -->
      <div class="modal-header">
        <div class="header-branding">
          <div class="bolt-badge-glow">
            <Icon name="bolt" size={22} />
          </div>
          <div>
            <div class="header-title-row">
              <h2 id="jev-modal-title" class="header-title">Decision Advisor &amp; BYOK Engine</h2>
              <span class="provider-pill">
                {isOfflineOnly ? "100% Offline Local Engine" : (jevStatus?.provider_name || activePreset.name)}
              </span>
            </div>
            <p class="header-subtitle">
              Free offline silicon heuristics by default — optionally connect TypeSafe JEV, SubQ, Cloudflare Clef, or a custom HTTPS endpoint.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="close-btn"
          onclick={() => (isOpen = false)}
          aria-label="Close modal"
          title="Close (Esc)"
        >
          <Icon name="close" size={16} />
        </button>
      </div>

      <nav class="log-controls" aria-label="Advisor views">
        <button aria-pressed={activeTab === "setup"} onclick={() => activeTab = "setup"}>Provider &amp; API Key</button>
        <button aria-pressed={activeTab === "telemetry"} onclick={() => { activeTab = "telemetry"; void refreshLog(); }}>Telemetry Log (Sent &amp; Received) <span class="provider-pill">{entries.length}</span></button>
      </nav>
      <div class="modal-body">
        {#if activeTab === "telemetry"}
          <div class="log-controls">
            <button disabled={!activeVolume || isEvaluating} onclick={handleTestActiveDrive}>Run Live Check on Current Drive</button>
            <button onclick={refreshLog}>Refresh</button>
            <button disabled={!entries.length} onclick={clearLog}>Clear Log</button>
          </div>
          <p>Every request sent and response received (both 100% local offline checks and optional remote BYOK calls) is shown verbatim below. API keys stay strictly in macOS Keychain (never logged), and drive names are redacted before remote transmission.</p>
          <small>The log keeps the most recent 50 entries.</small>
          <p role="status">{logMessage || feedbackMessage || ""}</p>
          {#each entries as entry (entry.id)}
            <article class="log-entry">
              <span class="provider-pill">{entry.mode === "local_offline" ? "100% Local Offline" : entry.mode === "remote_byok" ? "Remote BYOK • HTTP " + (entry.http_status ?? "unavailable") : entry.mode}</span>
              <h3>{entry.provider_name}</h3><p>{entry.endpoint_url}</p>
              <p><time datetime={entry.timestamp}>{entry.timestamp}</time> · {entry.latency_ms} ms</p>
              {#if entry.auth_header_redacted}<span class="provider-pill">Auth: Keychain-only</span>{/if}
              {#each entry.redacted_fields as field}<span class="provider-pill">Redacted: {field}</span>{/each}
              {#if !entry.success}<p>{entry.error_message || "Check failed."}</p>{/if}
              {#each [{ label: "Payload Sent (Request JSON)", value: entry.request_json }, { label: "Payload Received (Response JSON)", value: entry.response_json }] as payload}
                <div class="log-controls"><strong>{payload.label}</strong><button onclick={() => copyJson(payload.value)}>Copy JSON</button></div>
                <pre><code>{formatJson(payload.value)}</code></pre>
              {/each}
            </article>
          {:else}<p>No advisor checks recorded.</p>{/each}
        {:else}
        {#if !$capabilities?.supports_byok_network}
          <p>The advisor runs locally. Store editions disable provider HTTPS calls.
            <a href="https://rororangler.github.io/flashpulse-drive/trust/#privacy" target="_blank" rel="noreferrer">Read the offline privacy policy</a>.</p>
        {:else}
        <!-- Offline Local Engine vs. Adding an API Key Comparison Panel -->
        <section class="comparison-panel" aria-label="Offline Local Engine vs. Adding an API Key">
          <div class="comparison-header">
            <span class="section-label">Mode Comparison</span>
            <h3 class="comparison-heading">Offline Local Engine vs. Adding an API Key (What You Gain)</h3>
          </div>

          <div class="comparison-grid">
            <div class="compare-card offline-card" class:active-mode={isOfflineOnly}>
              <div class="compare-card-top">
                <span class="compare-icon green">
                  <Icon name="shield" size={16} />
                </span>
                <span class="compare-badge badge-green">No Key Needed</span>
              </div>
              <h4 class="compare-title">100% Free &amp; Offline by Default</h4>
              <p class="compare-desc">
                Runs completely on your Mac with zero network calls and zero bytes leaving your device:
              </p>
              <ul class="compare-list">
                <li>Deterministic silicon wear scoring &amp; thermal alerts</li>
                <li>ExFAT cluster geometry recommendations (16 KB – 4 MB)</li>
                <li>SMART / SD CID parsing, endurance stress tests &amp; space mapping</li>
              </ul>
            </div>

            <div class="compare-card cloud-card" class:active-mode={!isOfflineOnly}>
              <div class="compare-card-top">
                <span class="compare-icon indigo">
                  <Icon name="globe" size={16} />
                </span>
                <span class="compare-badge badge-indigo">Optional BYOK</span>
              </div>
              <h4 class="compare-title">What You Gain by Adding a Key</h4>
              <p class="compare-desc">
                Connect TypeSafe JEV, SubQ, Cloudflare Clef, or your own HTTPS endpoint for cloud second-opinions:
              </p>
              <ul class="compare-list">
                <li>Combines anonymized SMART, temperature &amp; wear metrics with cloud decision models</li>
                <li>Nuanced failure-pattern correlation &amp; custom fleet readiness policies</li>
                <li>Drive names redacted (<code>external_volume</code> / <code>internal_volume</code>) before send</li>
              </ul>
            </div>
          </div>
        </section>

        <!-- Provider Selector & Key Configuration Card -->
        <div class="config-card">
          <div class="config-header">
            <div class="config-title-group">
              <span class="section-label">BYOK Provider &amp; Credential Vault</span>
              <h3 class="config-heading">Select Decision Provider</h3>
            </div>

            <div class="vault-status-group">
              {#if jevStatus?.has_key}
                <div class="status-indicator active">
                  <span class="indicator-dot"></span>
                  <span class="indicator-text">Key Active ({jevStatus.provider_name || activePreset.shortName})</span>
                  {#if jevStatus.key_preview}
                    <span class="key-preview-tag">{jevStatus.key_preview}</span>
                  {/if}
                </div>
              {:else}
                <div class="status-indicator inactive">
                  <span class="indicator-dot inactive"></span>
                  <span class="indicator-text">Offline Local Silicon Mode</span>
                </div>
              {/if}
            </div>
          </div>

          <!-- Provider Preset Pills -->
          <div class="provider-grid" role="radiogroup" aria-label="Decision provider presets">
            {#each PROVIDER_OPTIONS as preset}
              <button
                type="button"
                role="radio"
                aria-checked={selectedProvider === preset.id}
                class="provider-card-btn"
                class:selected={selectedProvider === preset.id}
                onclick={() => selectProvider(preset.id)}
              >
                <div class="provider-card-top">
                  <span class="provider-name">{preset.shortName}</span>
                  <span class="provider-tag">
                    {preset.badge}
                  </span>
                </div>
                <span class="provider-desc">{preset.description}</span>
              </button>
            {/each}
          </div>

          <p class="provider-disclosure">TypeSafe JEV is an independent third-party service with no affiliation to the FlashPulse Drive author. It is one of several equal options and is never contacted unless you add a key.</p>

          <!-- Endpoint URL Input (Required for Clef/Custom, optional override for presets) -->
          <div class="endpoint-input-group">
            <label for="jev-endpoint-input" class="field-label">
              <span>HTTPS Decision Endpoint</span>
              {#if !activePreset.requiresCustomEndpoint}
                <span class="field-hint">(Optional override — defaults to {activePreset.defaultEndpoint})</span>
              {:else}
                <span class="field-hint required">(Required https:// URL)</span>
              {/if}
            </label>
            <input
              id="jev-endpoint-input"
              type="url"
              class="endpoint-text-input"
              placeholder={activePreset.endpointPlaceholder}
              bind:value={customEndpoint}
              spellcheck="false"
              autocomplete="off"
            />
          </div>

          <!-- API Key Input -->
          <div class="key-input-row">
            <div class="input-container">
              <label for="jev-api-key-input" class="sr-only">API Key</label>
              <input
                id="jev-api-key-input"
                type={showKey ? "text" : "password"}
                class="key-text-input"
                placeholder={jevStatus?.has_key ? `Enter new ${activePreset.shortName} key to replace Keychain secret…` : activePreset.keyPlaceholder}
                bind:value={apiKeyInput}
                spellcheck="false"
                autocomplete="off"
              />
              <button
                type="button"
                class="btn-toggle-eye"
                onclick={() => (showKey = !showKey)}
                aria-label={showKey ? "Hide API key" : "Show API key"}
                title={showKey ? "Hide key" : "Show key"}
              >
                <Icon name={showKey ? "eye-off" : "eye"} size={15} />
              </button>
            </div>

            <button
              type="button"
              class="btn-action btn-save"
              onclick={handleSaveKey}
              disabled={isSaving || !apiKeyInput.trim()}
            >
              {#if isSaving}
                <span class="spinner-tiny"></span>
                <span>Saving…</span>
              {:else}
                <Icon name="key" size={14} />
                <span>Save to Keychain</span>
              {/if}
            </button>

            {#if jevStatus?.has_key}
              <button
                type="button"
                class="btn-action btn-remove"
                onclick={handleRemoveKey}
                disabled={isRemoving}
                title="Remove stored key from Keychain"
              >
                {#if isRemoving}
                  <span class="spinner-tiny"></span>
                {:else}
                  <Icon name="trash" size={14} />
                  <span>Remove Key</span>
                {/if}
              </button>
            {/if}
          </div>

          <div class="config-footer-row">
            <span class="endpoint-note">
              Target API: <code>{resolvedTargetEndpoint}</code>
            </span>
            <span class="keychain-badge">
              <Icon name="lock" size={12} />
              <span>macOS Keychain (app.flashpulse.drive)</span>
            </span>
          </div>

          {#if feedbackMessage}
            <div
              class="feedback-banner"
              class:success={feedbackType === "success"}
              class:error={feedbackType === "error"}
              class:info={feedbackType === "info"}
              role="status"
            >
              <span class="feedback-icon">
                <Icon name={feedbackType === "success" ? "check" : feedbackType === "error" ? "warning" : "info"} size={15} />
              </span>
              <span class="feedback-text">{feedbackMessage}</span>
            </div>
          {/if}
        </div>

        <!-- Transparent Permission Explainer -->
        <PermissionExplainer
          permissionName="Optional Outbound HTTPS &amp; macOS Keychain Storage"
          whyNeeded="If you add a BYOK API key, FlashPulse Drive stores the secret in your macOS login Keychain and sends anonymized drive metrics over HTTPS only when you trigger a cloud evaluation."
          featuresGained={[
            "Remote structured second-opinion triage via TypeSafe JEV, SubQ, Cloudflare Clef, or your custom HTTPS endpoint",
            "Nuanced failure-pattern correlation and fleet policy checks on top of local SMART & thermal metrics",
            "Drive names are redacted to external_volume / internal_volume; zero file names or contents are ever transmitted",
          ]}
          howToDisable="Click 'Remove Key' above (or delete the 'app.flashpulse.drive' item in macOS Keychain Access) at any time to stop all outbound HTTPS calls and return instantly to 100% offline mode."
          systemSettingsPath="Keychain Access.app → login → app.flashpulse.drive"
          isGranted={Boolean(jevStatus?.has_key)}
        />

        {/if}
        <!-- Live Drive Telemetry Triage Section -->
        <div class="triage-section">
          <div class="triage-header">
            <div>
              <span class="section-label">Live Evaluation</span>
              <h3 class="triage-heading">Active Drive Telemetry Triage</h3>
            </div>

            <div class="triage-drive-pill">
              <span class="drive-pulse-dot"></span>
              <Icon name="drive" size={13} />
              <span class="drive-name">
                {activeVolume ? `${activeVolume.name || "Drive"} (${activeVolume.file_system})` : "No Volume Selected (Using Profile)"}
              </span>
              {#if activeVolume?.is_removable}
                <span class="removable-badge">Removable</span>
              {/if}
            </div>
          </div>

          <div class="triage-action-bar">
            <p class="triage-instructions">
              {isOfflineOnly
                ? "Runs FlashPulse Drive's built-in local silicon heuristics engine completely offline for an instant readiness and cluster geometry verdict."
                : `Transmits sanitized, volume-redacted geometry and wear ratios to ${jevStatus?.provider_name || activePreset.name} (with automatic offline silicon fallback).`}
            </p>
            <button
              type="button"
              class="btn-action btn-evaluate"
              onclick={handleTestActiveDrive}
              disabled={isEvaluating}
            >
              {#if isEvaluating}
                <span class="spinner-tiny"></span>
                <span>Evaluating Drive Silicon…</span>
              {:else}
                <Icon name="bolt" size={14} />
                <span>Test with Active Drive</span>
              {/if}
            </button>
          </div>

          {#if verdict}
            <div
              class="verdict-card"
              class:optimal={verdict.risk_tier === "optimal"}
              class:advisory={verdict.risk_tier === "advisory"}
              class:critical={verdict.risk_tier === "critical"}
            >
              <div class="verdict-top-bar">
                <div class="verdict-primary-badges">
                  {#if verdict.safe_to_operate}
                    <div class="badge-safe">
                      <Icon name="check" size={13} />
                      <span>Safe to Operate</span>
                    </div>
                  {:else}
                    <div class="badge-unsafe">
                      <Icon name="warning" size={13} />
                      <span>Critical Risk — Unsafe</span>
                    </div>
                  {/if}

                  <div
                    class="badge-tier"
                    class:tier-optimal={verdict.risk_tier === "optimal"}
                    class:tier-advisory={verdict.risk_tier === "advisory"}
                    class:tier-critical={verdict.risk_tier === "critical"}
                  >
                    <span class="tier-label">{verdict.risk_tier.toUpperCase()} TIER</span>
                  </div>

                  <div class="badge-source">
                    <Icon name={sourceIcon(verdict.source)} size={12} />
                    <span>{verdict.source}</span>
                  </div>
                </div>

                <div class="verdict-confidence">
                  <span class="conf-label">Confidence:</span>
                  <span class="conf-value">{confidencePercent(verdict.confidence)}%</span>
                </div>
              </div>

              {#if verdict.recommended_cluster_kb}
                <div class="cluster-recommendation-box">
                  <div class="rec-icon">
                    <Icon name="sliders" size={16} />
                  </div>
                  <div class="rec-content">
                    <span class="rec-heading">Recommended Cluster Size: {verdict.recommended_cluster_kb} KB</span>
                    <span class="rec-sub">
                      Optimal allocation block unit for this media capacity. Reduces write amplification and aligns writes with flash erase boundaries.
                    </span>
                  </div>
                </div>
              {/if}

              <div class="analysis-box">
                <div class="analysis-header-row">
                  <span class="analysis-title">Telemetry Analysis &amp; Diagnostics</span>
                  {#if evaluatedVolumeName}
                    <span class="evaluated-drive-tag">{evaluatedVolumeName}</span>
                  {/if}
                </div>
                <p class="analysis-text">{verdict.plain_analysis}</p>
              </div>
            </div>
          {/if}
        </div>
        {/if}
      </div>

      <!-- Modal Footer -->
      <div class="modal-footer">
        <div class="footer-guarantee">
          <Icon name="shield" size={14} />
          <span>Zero File Content Inspected • Keychain Protected • 100% Offline Fallback</span>
        </div>
        <button type="button" class="btn-done" onclick={() => (isOpen = false)}>Done</button>
      </div>
    </div>
  </div>
{/if}

<style lang="postcss">
  @import "./jev-modal/jevModal.css";
</style>
