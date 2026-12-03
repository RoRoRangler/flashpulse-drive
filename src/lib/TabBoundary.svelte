<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    tabName = "Module",
    icon = "warning",
    children,
  }: {
    tabName?: string;
    icon?: string;
    children?: Snippet;
  } = $props();

  function handleError(err: unknown, _reset: () => void) {
    console.error(`[TabBoundary] Handled error in ${tabName}:`, err);
  }

  function formatErrorMessage(err: unknown): string {
    if (err instanceof Error) return err.message;
    if (typeof err === "object" && err !== null && "message" in err) {
      return String((err as { message: unknown }).message);
    }
    return String(err);
  }
</script>

<svelte:boundary onerror={handleError}>
  {@render children?.()}
  {#snippet failed(error, reset)}
    <div class="tab-fallback-card">
      <div class="fallback-glow-orb"></div>
      <div class="fallback-icon-wrap">
        <span class="fallback-icon">
          <Icon name={icon} size={24} />
        </span>
      </div>
      <div class="fallback-content">
        <div class="fallback-badge">Local Tab Isolation Guard</div>
        <h3 class="fallback-title">{tabName} encountered an unexpected state</h3>
        <p class="fallback-desc">
          The forward-facing application and navigation shell are completely unaffected.
          Other tabs, cached storage data, and background tasks continue running smoothly.
        </p>

        {#if error}
          <div class="fallback-details">
            <span class="error-msg-label">Diagnostic Exception:</span>
            <code class="error-msg-code">{formatErrorMessage(error)}</code>
          </div>
        {/if}

        <div class="fallback-actions">
          <button type="button" class="btn-fallback-retry" onclick={reset}>
            <Icon name="refresh" size={14} />
            <span>Reload {tabName}</span>
          </button>
          <button type="button" class="btn-fallback-report" onclick={() => console.info("Reported error:", error)}>
            <Icon name="info" size={14} />
            <span>Copy Diagnostic Trace</span>
          </button>
        </div>
      </div>
    </div>
  {/snippet}
</svelte:boundary>

<style>
  .tab-fallback-card {
    position: relative;
    overflow: hidden;
    margin: 32px auto;
    max-width: 680px;
    padding: 36px 32px;
    background: radial-gradient(130% 120% at 50% 0%, rgba(30, 41, 59, 0.75) 0%, rgba(15, 23, 42, 0.95) 100%);
    border: 1px solid rgba(239, 68, 68, 0.28);
    border-radius: 16px;
    box-shadow: 0 20px 45px -12px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.08);
    display: flex;
    gap: 24px;
    align-items: flex-start;
  }

  .fallback-glow-orb {
    position: absolute;
    top: -40px;
    right: -40px;
    width: 180px;
    height: 180px;
    background: radial-gradient(circle, rgba(239, 68, 68, 0.15) 0%, transparent 70%);
    pointer-events: none;
    border-radius: 50%;
  }

  .fallback-icon-wrap {
    flex-shrink: 0;
    width: 52px;
    height: 52px;
    border-radius: 12px;
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .fallback-icon {
    font-size: 26px;
  }

  .fallback-content {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .fallback-badge {
    align-self: flex-start;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 3px 9px;
    border-radius: 6px;
    background: rgba(239, 68, 68, 0.15);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.3);
  }

  .fallback-title {
    margin: 0;
    font-size: 18px;
    font-weight: 700;
    color: #f8fafc;
    letter-spacing: -0.01em;
  }

  .fallback-desc {
    margin: 0;
    font-size: 13px;
    line-height: 1.55;
    color: #94a3b8;
  }

  .fallback-details {
    margin-top: 6px;
    padding: 10px 14px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.07);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .error-msg-label {
    font-size: 11px;
    color: #64748b;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .error-msg-code {
    font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
    font-size: 12px;
    color: #fca5a5;
    word-break: break-word;
  }

  .fallback-actions {
    margin-top: 10px;
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }

  .btn-fallback-retry {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 18px;
    border-radius: 8px;
    background: #3b82f6;
    color: #ffffff;
    font-size: 13px;
    font-weight: 600;
    border: none;
    cursor: pointer;
    transition: background 0.15s ease, transform 0.1s ease;
  }

  .btn-fallback-retry:hover {
    background: #2563eb;
    transform: translateY(-1px);
  }

  .btn-fallback-report {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 16px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.07);
    color: #cbd5e1;
    font-size: 13px;
    font-weight: 500;
    border: 1px solid rgba(255, 255, 255, 0.12);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .btn-fallback-report:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #f8fafc;
  }
</style>
