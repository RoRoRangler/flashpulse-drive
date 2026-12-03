<script lang="ts">
  import Icon from "./Icon.svelte";

  let {
    permissionName,
    whyNeeded,
    featuresGained = [],
    howToDisable,
    systemSettingsPath = "",
    isGranted = false,
    compact = false,
  }: {
    permissionName: string;
    whyNeeded: string;
    featuresGained?: string[];
    howToDisable: string;
    systemSettingsPath?: string;
    isGranted?: boolean;
    compact?: boolean;
  } = $props();
</script>

{#snippet bodyContent()}
  <div class="pe-sections">
    <div class="pe-section">
      <div class="pe-section-label">
        <Icon name="info" size={13} />
        <span>1. Why we're asking</span>
      </div>
      <p class="pe-text">{whyNeeded}</p>
    </div>

    <div class="pe-section">
      <div class="pe-section-label">
        <Icon name="bolt" size={13} />
        <span>2. Features unlocked</span>
      </div>
      {#if featuresGained.length > 0}
        <ul class="pe-list">
          {#each featuresGained as feat}
            <li>{feat}</li>
          {/each}
        </ul>
      {:else}
        <p class="pe-text">Enables the requested system capability only when invoked.</p>
      {/if}
    </div>

    <div class="pe-section">
      <div class="pe-section-label">
        <Icon name="lock" size={13} />
        <span>3. How to turn off later</span>
      </div>
      <p class="pe-text">{howToDisable}</p>
      {#if systemSettingsPath}
        <div class="pe-path-row">
          <code class="pe-settings-path">{systemSettingsPath}</code>
        </div>
      {/if}
    </div>
  </div>
{/snippet}

{#if compact}
  <details class="pe-card pe-compact" class:granted={isGranted}>
    <summary class="pe-summary">
      <span class="pe-summary-left">
        <span class="pe-icon-badge" class:granted={isGranted}>
          <Icon name={isGranted ? "check" : "shield"} size={14} />
        </span>
        <span class="pe-summary-titles">
          <span class="pe-name">{permissionName}</span>
          <span class="pe-sub-hint">Why we ask • What you gain • How to turn off</span>
        </span>
      </span>
      <span class="pe-status-pill" class:granted={isGranted}>
        {isGranted ? "Active" : "Details"}
      </span>
    </summary>
    <div class="pe-compact-body">
      {@render bodyContent()}
    </div>
  </details>
{:else}
  <section class="pe-card" class:granted={isGranted} aria-label={permissionName}>
    <header class="pe-header">
      <div class="pe-title-wrap">
        <span class="pe-icon-badge" class:granted={isGranted}>
          <Icon name={isGranted ? "check" : "shield"} size={15} />
        </span>
        <div>
          <h4 class="pe-name">{permissionName}</h4>
          <span class="pe-sub-hint">Permission Transparency • Why • Benefit • Revocation</span>
        </div>
      </div>
      <span class="pe-status-pill" class:granted={isGranted}>
        {isGranted ? "Granted" : "On-Demand"}
      </span>
    </header>
    {@render bodyContent()}
  </section>
{/if}

<style>
  .pe-card {
    background: var(--fp-surface-elevated, var(--bg-card, rgba(15, 23, 42, 0.72)));
    border: 1px solid var(--fp-border, var(--flashpulse-border, rgba(255, 255, 255, 0.12)));
    border-radius: 12px;
    padding: 14px 16px;
    color: var(--fp-text, var(--flashpulse-text, #f1f5f9));
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .pe-card.granted {
    border-color: var(--fp-success-border, rgba(16, 185, 129, 0.35));
    background: var(--fp-success-bg, rgba(16, 185, 129, 0.06));
  }

  .pe-card.pe-compact {
    padding: 0;
    gap: 0;
  }

  .pe-header,
  .pe-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .pe-summary {
    padding: 11px 14px;
    cursor: pointer;
    list-style: none;
    user-select: none;
  }

  .pe-summary::-webkit-details-marker {
    display: none;
  }

  .pe-summary:focus-visible {
    outline: 2px solid var(--fp-accent, var(--flashpulse-accent, #6366f1));
    outline-offset: -2px;
    border-radius: 12px;
  }

  .pe-compact-body {
    padding: 0 14px 14px;
    border-top: 1px solid var(--fp-border, var(--flashpulse-border, rgba(255, 255, 255, 0.08)));
    padding-top: 12px;
  }

  .pe-title-wrap,
  .pe-summary-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .pe-summary-titles {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .pe-icon-badge {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    background: var(--fp-accent-soft, rgba(99, 102, 241, 0.16));
    color: var(--fp-accent-text, #a5b4fc);
    border: 1px solid var(--fp-accent-border, rgba(99, 102, 241, 0.32));
  }

  .pe-icon-badge.granted {
    background: rgba(16, 185, 129, 0.16);
    color: #34d399;
    border-color: rgba(16, 185, 129, 0.35);
  }

  .pe-name {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
    color: var(--fp-text, var(--flashpulse-text, #f8fafc));
    line-height: 1.25;
  }

  .pe-sub-hint {
    display: block;
    font-size: 11px;
    color: var(--fp-text-muted, var(--flashpulse-text-muted, #94a3b8));
    line-height: 1.3;
  }

  .pe-status-pill {
    font-size: 10.5px;
    font-weight: 700;
    padding: 3px 9px;
    border-radius: 999px;
    white-space: nowrap;
    flex-shrink: 0;
    background: var(--fp-pill-bg, rgba(148, 163, 184, 0.14));
    color: var(--fp-text-muted, var(--flashpulse-text-muted, #cbd5e1));
    border: 1px solid var(--fp-border, rgba(148, 163, 184, 0.28));
  }

  .pe-status-pill.granted {
    background: rgba(16, 185, 129, 0.15);
    color: #10b981;
    border-color: rgba(16, 185, 129, 0.35);
  }

  .pe-sections {
    display: grid;
    grid-template-columns: 1fr;
    gap: 10px;
  }

  .pe-section {
    background: var(--fp-surface-inner, rgba(128, 128, 128, 0.07));
    border: 1px solid var(--fp-border-subtle, rgba(148, 163, 184, 0.14));
    border-radius: 8px;
    padding: 9px 11px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .pe-section-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--fp-accent-text, #818cf8);
  }

  .pe-text {
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--fp-text, var(--flashpulse-text, #e2e8f0));
  }

  .pe-list {
    margin: 2px 0 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    line-height: 1.4;
    color: var(--fp-text, var(--flashpulse-text, #e2e8f0));
  }

  .pe-path-row {
    margin-top: 4px;
  }

  .pe-settings-path {
    display: inline-block;
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 11px;
    padding: 2px 7px;
    border-radius: 5px;
    background: var(--fp-code-bg, rgba(15, 23, 42, 0.55));
    color: var(--fp-code-text, #38bdf8);
    border: 1px solid var(--fp-border-subtle, rgba(148, 163, 184, 0.2));
    word-break: break-word;
  }
</style>
