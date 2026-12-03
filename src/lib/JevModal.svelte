<script lang="ts">
  import { capabilities } from "./capabilities";
  import { invoke } from "@tauri-apps/api/core";
  import type { AdvisorTelemetryEntry, Volume, JevStatus, JevDriveTelemetry, JevTriageVerdict, DriveHealth } from "./types";
  import Icon from "./ui/Icon.svelte";
  import PermissionExplainer from "./ui/PermissionExplainer.svelte";

  type ProviderId = "typesafe" | "subq" | "cloudflare_clef" | "custom";

  interface ProviderOption {
    id: ProviderId;
    name: string;
    shortName: string;
    badge: string;
    defaultEndpoint: string;
    requiresCustomEndpoint: boolean;
    keyPlaceholder: string;
    endpointPlaceholder: string;
    description: string;
  }

  const PROVIDER_OPTIONS: ProviderOption[] = [
    {
      id: "typesafe",
      name: "TypeSafe JEV System One",
      shortName: "TypeSafe JEV",
      badge: "Preset",
      defaultEndpoint: "https://api.typesafe.ai/v1/systemone",
      requiresCustomEndpoint: false,
      keyPlaceholder: "Paste TypeSafe JEV API Key (ts_live_...)",
      endpointPlaceholder: "https://api.typesafe.ai/v1/systemone",
      description: "Typed low-latency silicon endurance & cluster geometry advisor.",
    },
    {
      id: "subq",
      name: "SubQ (subq.ai)",
      shortName: "SubQ",
      badge: "Preset",
      defaultEndpoint: "https://api.subq.ai/v1/evaluate",
      requiresCustomEndpoint: false,
      keyPlaceholder: "Paste SubQ API Key (subq_...)",
      endpointPlaceholder: "https://api.subq.ai/v1/evaluate",
      description: "Structured decision model triage via subq.ai.",
    },
    {
      id: "cloudflare_clef",
      name: "Cloudflare Clef",
      shortName: "Cloudflare Clef",
      badge: "Worker",
      defaultEndpoint: "",
      requiresCustomEndpoint: true,
      keyPlaceholder: "Paste Clef / Worker Bearer Token",
      endpointPlaceholder: "https://your-clef-worker.workers.dev/evaluate",
      description: "Route telemetry verdicts through your own Cloudflare Clef Worker.",
    },
    {
      id: "custom",
      name: "Custom HTTPS Endpoint",
      shortName: "Custom HTTPS",
      badge: "Custom",
      defaultEndpoint: "",
      requiresCustomEndpoint: true,
      keyPlaceholder: "Paste Bearer / API Key for custom endpoint",
      endpointPlaceholder: "https://decision-api.yourdomain.com/v1/triage",
      description: "Any private or team-hosted HTTPS decision endpoint.",
    },
  ];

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
      await navigator.clipboard.writeText(JSON.stringify(value, null, 2));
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

  function isValidProviderId(id: string | undefined): id is ProviderId {
    return (
      id === "typesafe" ||
      id === "subq" ||
      id === "cloudflare_clef" ||
      id === "custom"
    );
  }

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
                <pre><code>{JSON.stringify(payload.value, null, 2)}</code></pre>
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
                    <Icon name={verdict.source.toLowerCase().includes("local") ? "cpu" : "globe"} size={12} />
                    <span>{verdict.source}</span>
                  </div>
                </div>

                <div class="verdict-confidence">
                  <span class="conf-label">Confidence:</span>
                  <span class="conf-value">{Math.round(verdict.confidence * 100)}%</span>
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

<style>
  .log-controls { display:flex; gap:.5rem; flex-wrap:wrap; align-items:center; }
  nav.log-controls, .log-entry { padding:1rem; border-bottom:1px solid var(--fp-border); }
  .log-controls button { background:var(--fp-surface); color:var(--fp-text-strong); border:1px solid var(--fp-border); border-radius:.5rem; padding:.45rem .7rem; }
  .log-controls button[aria-pressed="true"] { border-color:var(--fp-accent-text); }
  .log-controls button:disabled { opacity:.5; }
  .log-entry { overflow-wrap:anywhere; }
  .log-entry pre { overflow:auto; background:var(--fp-surface); padding:.75rem; margin:.5rem 0; }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .modal-backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 10000;
    padding: 24px;
    animation: fadeIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .backdrop-scrim {
    position: fixed;
    inset: 0;
    background: rgba(4, 7, 13, 0.65);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: none;
    padding: 0;
    cursor: default;
  }

  .modal-window {
    position: relative;
    z-index: 1;
    background: var(--fp-surface-elevated, rgba(18, 22, 36, 0.98));
    border: 1px solid var(--fp-border-highlight, rgba(255, 255, 255, 0.14));
    box-shadow: var(--fp-shadow-modal, 0 32px 80px rgba(0, 0, 0, 0.75));
    border-radius: 18px;
    width: 100%;
    max-width: 880px;
    max-height: 88vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    color: var(--fp-text, #f8fafc);
    animation: scaleIn 0.22s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 20px 24px 16px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }

  .header-branding {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .bolt-badge-glow {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: rgba(99, 102, 241, 0.16);
    border: 1px solid rgba(99, 102, 241, 0.4);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--fp-accent-text, #a5b4fc);
    flex-shrink: 0;
  }

  .header-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .header-title {
    font-size: 18px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    letter-spacing: -0.02em;
    margin: 0;
  }

  .provider-pill {
    font-size: 11px;
    font-weight: 700;
    background: rgba(99, 102, 241, 0.16);
    color: var(--fp-accent-text, #a5b4fc);
    border: 1px solid rgba(99, 102, 241, 0.38);
    padding: 2px 9px;
    border-radius: 999px;
    letter-spacing: 0.03em;
  }

  .header-subtitle {
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
    margin: 3px 0 0;
    line-height: 1.4;
  }

  .close-btn {
    background: var(--fp-surface2, rgba(148, 163, 184, 0.12));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text-muted, #94a3b8);
    border-radius: 8px;
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: all 0.15s ease;
    flex-shrink: 0;
  }

  .close-btn:hover {
    background: var(--fp-surface);
    color: var(--fp-text-strong, #ffffff);
  }

  .modal-body {
    flex: 1;
    overflow-y: auto;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  /* Mode Comparison Panel */
  .comparison-panel {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .comparison-header {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .comparison-heading {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text, #f8fafc);
    margin: 0;
  }

  .comparison-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  @media (max-width: 680px) {
    .comparison-grid {
      grid-template-columns: 1fr;
    }
  }

  .compare-card {
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.09));
    border-radius: 12px;
    padding: 13px 14px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .compare-card.offline-card.active-mode {
    border-color: rgba(22, 163, 74, 0.42);
    background: rgba(22, 163, 74, 0.06);
  }

  .compare-card.cloud-card.active-mode {
    border-color: rgba(99, 102, 241, 0.45);
    background: rgba(99, 102, 241, 0.08);
  }

  .compare-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .compare-icon {
    width: 26px;
    height: 26px;
    border-radius: 7px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .compare-icon.green {
    background: rgba(22, 163, 74, 0.16);
    color: var(--fp-green, #22c55e);
  }

  .compare-icon.indigo {
    background: rgba(99, 102, 241, 0.16);
    color: var(--fp-accent-text, #a5b4fc);
  }

  .compare-badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 7px;
    border-radius: 4px;
  }

  .compare-badge.badge-green {
    background: rgba(22, 163, 74, 0.16);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.35);
  }

  .compare-badge.badge-indigo {
    background: rgba(99, 102, 241, 0.16);
    color: var(--fp-accent-text, #a5b4fc);
    border: 1px solid rgba(99, 102, 241, 0.35);
  }

  .compare-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text-strong, #f1f5f9);
    margin: 0;
  }

  .compare-desc {
    font-size: 11.5px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.4;
    margin: 0;
  }

  .compare-list {
    margin: 0;
    padding-left: 16px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11.5px;
    color: var(--fp-text, #cbd5e1);
    line-height: 1.4;
  }

  .compare-list code {
    font-size: 10.5px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.3));
    border: 1px solid var(--fp-border);
    padding: 1px 4px;
    border-radius: 3px;
    color: var(--fp-cyan, #06b6d4);
  }

  /* Configuration Card */
  .config-card {
    background: var(--fp-surface, rgba(255, 255, 255, 0.025));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.09));
    border-radius: 14px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .config-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .section-label {
    font-size: 10px;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.06em;
    color: var(--fp-accent-text, #818cf8);
  }

  .config-heading {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    margin: 2px 0 0;
  }

  .vault-status-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .status-indicator {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--fp-green, #22c55e);
    background: rgba(22, 163, 74, 0.1);
    border: 1px solid rgba(22, 163, 74, 0.3);
    padding: 3px 10px;
    border-radius: 999px;
  }

  .status-indicator.inactive {
    color: var(--fp-text-muted, #94a3b8);
    background: var(--fp-surface2, rgba(148, 163, 184, 0.08));
    border-color: var(--fp-border, rgba(255, 255, 255, 0.12));
  }

  .indicator-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--fp-green, #10b981);
    box-shadow: 0 0 8px var(--fp-green, #10b981);
  }

  .indicator-dot.inactive {
    background: var(--fp-text-muted, #64748b);
    box-shadow: none;
  }

  .key-preview-tag {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 11px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.4));
    border: 1px solid var(--fp-border);
    padding: 1px 6px;
    border-radius: 4px;
    color: var(--fp-text, #e2e8f0);
    margin-left: 2px;
  }

  /* Provider Pills */
  .provider-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }

  @media (max-width: 760px) {
    .provider-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .provider-card-btn {
    text-align: left;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.25));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    border-radius: 10px;
    padding: 9px 10px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 4px;
    transition: all 0.15s ease;
    color: var(--fp-text, #e2e8f0);
  }

  .provider-card-btn:hover {
    border-color: rgba(99, 102, 241, 0.45);
    background: rgba(99, 102, 241, 0.08);
  }

  .provider-card-btn.selected {
    border-color: var(--fp-accent, #6366f1);
    background: rgba(99, 102, 241, 0.14);
    box-shadow: 0 0 0 1px rgba(99, 102, 241, 0.35);
  }

  .provider-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }

  .provider-name {
    font-size: 12px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
  }

  .provider-tag {
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--fp-surface, rgba(148, 163, 184, 0.16));
    color: var(--fp-text-muted, #cbd5e1);
  }

  .provider-disclosure {
    font-size: 0.8rem;
    line-height: 1.45;
    color: var(--fp-text-muted, #94a3b8);
  }

  .provider-desc {
    font-size: 10.5px;
    line-height: 1.35;
    color: var(--fp-text-muted, #94a3b8);
  }

  .endpoint-input-group {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .field-label {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--fp-text, #e2e8f0);
  }

  .field-hint {
    font-size: 11px;
    font-weight: 400;
    color: var(--fp-text-muted, #94a3b8);
  }

  .field-hint.required {
    color: var(--fp-yellow, #fbbf24);
  }

  .endpoint-text-input {
    width: 100%;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    border-radius: 8px;
    padding: 8px 12px;
    font-size: 12px;
    color: var(--fp-text-strong, #f8fafc);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    transition: all 0.15s ease;
  }

  .endpoint-text-input:focus {
    outline: none;
    border-color: var(--fp-accent, #6366f1);
    box-shadow: 0 0 0 2px rgba(99, 102, 241, 0.25);
  }

  .key-input-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .input-container {
    flex: 1;
    min-width: 260px;
    position: relative;
    display: flex;
    align-items: center;
  }

  .key-text-input {
    width: 100%;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    border-radius: 8px;
    padding: 9px 38px 9px 12px;
    font-size: 12.5px;
    color: var(--fp-text-strong, #f8fafc);
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    transition: all 0.15s ease;
  }

  .key-text-input:focus {
    outline: none;
    border-color: var(--fp-accent, #6366f1);
    box-shadow: 0 0 0 2px rgba(99, 102, 241, 0.25);
    background: var(--fp-surface, rgba(0, 0, 0, 0.5));
  }

  .btn-toggle-eye {
    position: absolute;
    right: 8px;
    background: transparent;
    border: none;
    color: var(--fp-text-muted, #94a3b8);
    cursor: pointer;
    padding: 4px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .btn-toggle-eye:hover {
    color: var(--fp-text, #f8fafc);
  }

  .btn-action {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 9px 14px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    white-space: nowrap;
  }

  .btn-save {
    background: linear-gradient(135deg, #4f46e5, #6366f1);
    color: #ffffff;
    border: 1px solid rgba(255, 255, 255, 0.15);
    box-shadow: 0 2px 10px rgba(99, 102, 241, 0.3);
  }

  .btn-save:hover:not(:disabled) {
    background: linear-gradient(135deg, #4338ca, #4f46e5);
    transform: translateY(-1px);
  }

  .btn-save:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .btn-remove {
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: #f87171;
  }

  .btn-remove:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.2);
    border-color: rgba(239, 68, 68, 0.45);
  }

  .config-footer-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    font-size: 11px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .endpoint-note code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    color: var(--fp-text, #cbd5e1);
    background: var(--fp-surface2, rgba(255, 255, 255, 0.06));
    padding: 1px 6px;
    border-radius: 4px;
  }

  .keychain-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--fp-accent-text, #a5b4fc);
    font-weight: 500;
  }

  .feedback-banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: 8px;
    font-size: 12px;
    line-height: 1.4;
  }

  .feedback-banner.success {
    background: rgba(22, 163, 74, 0.12);
    border: 1px solid rgba(22, 163, 74, 0.3);
    color: var(--fp-green, #22c55e);
  }

  .feedback-banner.error {
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    color: var(--fp-red, #ef4444);
  }

  .feedback-banner.info {
    background: rgba(99, 102, 241, 0.12);
    border: 1px solid rgba(99, 102, 241, 0.3);
    color: var(--fp-accent-text, #c7d2fe);
  }

  /* Triage Section */
  .triage-section {
    background: var(--fp-surface, rgba(255, 255, 255, 0.025));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 14px;
    padding: 16px 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .triage-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .triage-heading {
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    margin: 2px 0 0;
  }

  .triage-drive-pill {
    display: flex;
    align-items: center;
    gap: 7px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.38));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    padding: 4px 10px;
    border-radius: 999px;
    font-size: 11.5px;
    color: var(--fp-text, #e2e8f0);
  }

  .drive-pulse-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--fp-accent, #6366f1);
    box-shadow: 0 0 6px var(--fp-accent, #6366f1);
  }

  .removable-badge {
    font-size: 9px;
    font-weight: 700;
    background: rgba(217, 119, 6, 0.18);
    color: var(--fp-yellow, #fbbf24);
    border: 1px solid rgba(217, 119, 6, 0.4);
    padding: 1px 5px;
    border-radius: 4px;
    text-transform: uppercase;
  }

  .triage-action-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.2));
    border-radius: 10px;
    padding: 10px 14px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
  }

  .triage-instructions {
    font-size: 12px;
    color: var(--fp-text-muted, #94a3b8);
    line-height: 1.45;
    margin: 0;
    flex: 1;
    min-width: 240px;
  }

  .btn-evaluate {
    background: linear-gradient(135deg, #059669, #10b981);
    border: 1px solid rgba(255, 255, 255, 0.2);
    box-shadow: 0 2px 12px rgba(16, 185, 129, 0.3);
    color: #ffffff;
    font-size: 12.5px;
    padding: 9px 16px;
  }

  .btn-evaluate:hover:not(:disabled) {
    background: linear-gradient(135deg, #047857, #059669);
    transform: translateY(-1px);
  }

  .btn-evaluate:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  /* Verdict Card */
  .verdict-card {
    background: var(--fp-surface2, rgba(0, 0, 0, 0.35));
    border-radius: 12px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    animation: fadeIn 0.25s ease-out;
  }

  .verdict-card.optimal {
    border-color: rgba(22, 163, 74, 0.4);
    background: rgba(22, 163, 74, 0.06);
  }

  .verdict-card.advisory {
    border-color: rgba(217, 119, 6, 0.4);
    background: rgba(217, 119, 6, 0.06);
  }

  .verdict-card.critical {
    border-color: rgba(220, 38, 38, 0.4);
    background: rgba(220, 38, 38, 0.08);
  }

  .verdict-top-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.06));
    padding-bottom: 12px;
  }

  .verdict-primary-badges {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .badge-safe {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: rgba(22, 163, 74, 0.16);
    color: var(--fp-green, #22c55e);
    border: 1px solid rgba(22, 163, 74, 0.4);
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 700;
  }

  .badge-unsafe {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: rgba(220, 38, 38, 0.18);
    color: var(--fp-red, #ef4444);
    border: 1px solid rgba(220, 38, 38, 0.45);
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 700;
  }

  .badge-tier {
    font-size: 11px;
    font-weight: 700;
    padding: 3px 8px;
    border-radius: 6px;
    letter-spacing: 0.04em;
  }

  .badge-tier.tier-optimal {
    background: rgba(22, 163, 74, 0.15);
    color: var(--fp-green, #10b981);
    border: 1px solid rgba(22, 163, 74, 0.3);
  }

  .badge-tier.tier-advisory {
    background: rgba(217, 119, 6, 0.15);
    color: var(--fp-yellow, #fbbf24);
    border: 1px solid rgba(217, 119, 6, 0.3);
  }

  .badge-tier.tier-critical {
    background: rgba(220, 38, 38, 0.15);
    color: var(--fp-red, #ef4444);
    border: 1px solid rgba(220, 38, 38, 0.35);
  }

  .badge-source {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.06));
    color: var(--fp-text, #cbd5e1);
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
    padding: 3px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
  }

  .verdict-confidence {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }

  .conf-label {
    color: var(--fp-text-muted, #94a3b8);
  }

  .conf-value {
    color: var(--fp-text-strong, #f1f5f9);
    font-weight: 700;
    background: var(--fp-surface, rgba(255, 255, 255, 0.08));
    padding: 2px 7px;
    border-radius: 4px;
  }

  .cluster-recommendation-box {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    background: rgba(99, 102, 241, 0.1);
    border: 1px solid rgba(99, 102, 241, 0.32);
    border-radius: 8px;
    padding: 10px 12px;
  }

  .rec-icon {
    color: var(--fp-accent-text, #a5b4fc);
    flex-shrink: 0;
    margin-top: 2px;
  }

  .rec-content {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rec-heading {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--fp-text-strong, #e0e7ff);
  }

  .rec-sub {
    font-size: 11px;
    color: var(--fp-accent-text, #a5b4fc);
    line-height: 1.4;
  }

  .analysis-box {
    background: var(--fp-surface, rgba(0, 0, 0, 0.25));
    border-radius: 8px;
    padding: 12px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.05));
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .analysis-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .analysis-title {
    font-size: 11px;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted, #94a3b8);
  }

  .evaluated-drive-tag {
    font-size: 10.5px;
    color: var(--fp-text, #cbd5e1);
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    padding: 1px 6px;
    border-radius: 4px;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  }

  .analysis-text {
    font-size: 12.5px;
    color: var(--fp-text-strong, #f1f5f9);
    line-height: 1.55;
    margin: 0;
  }

  /* Modal Footer */
  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 24px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface2, rgba(0, 0, 0, 0.2));
  }

  .footer-guarantee {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
    color: var(--fp-text-muted, #94a3b8);
  }

  .btn-done {
    background: var(--fp-surface, rgba(255, 255, 255, 0.08));
    border: 1px solid var(--fp-border-highlight, rgba(255, 255, 255, 0.15));
    color: var(--fp-text-strong, #ffffff);
    font-size: 12.5px;
    font-weight: 600;
    padding: 7px 18px;
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .btn-done:hover {
    background: var(--fp-surface2, rgba(255, 255, 255, 0.15));
  }

  .spinner-tiny {
    width: 13px;
    height: 13px;
    border: 2px solid rgba(255, 255, 255, 0.3);
    border-top-color: #ffffff;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    display: inline-block;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes scaleIn {
    from { opacity: 0; transform: scale(0.96) translateY(8px); }
    to { opacity: 1; transform: scale(1) translateY(0); }
  }
  @media (max-width: 768px) {
    .modal-window { max-height: calc(100dvh - env(safe-area-inset-top) - env(safe-area-inset-bottom) - 1rem); }
    .modal-header { padding-inline: 12px; }
    .modal-window button { min-height: 44px; }
  }
</style>
