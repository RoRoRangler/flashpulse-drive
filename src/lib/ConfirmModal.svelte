<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import Icon from "./ui/Icon.svelte";

  let {
    open = false,
    mode = "confirm",
    title = "Are you sure?",
    message = "",
    confirmLabel = "OK",
    cancelLabel = "Cancel",
    dangerous = false,
    safetyTier = null,
    safetyHeadline = "",
    safetyExplanation = "",
    reassuranceNote = "",
    itemsPreview = [],
    onConfirm,
    onCancel,
    onClose,
  }: {
    open?: boolean;
    mode?: "confirm" | "error";
    title?: string;
    message?: string;
    confirmLabel?: string;
    cancelLabel?: string;
    dangerous?: boolean;
    safetyTier?: "safe_to_purge" | "review_contents" | "high_caution" | null;
    safetyHeadline?: string;
    safetyExplanation?: string;
    reassuranceNote?: string;
    itemsPreview?: Array<{ name: string; size?: string; badge?: string }>;
    onConfirm?: () => void;
    onCancel?: () => void;
    onClose?: () => void;
  } = $props();

  function handleKeyDown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      handleClose();
    }
  }

  function handleClose() {
    onCancel?.();
    onClose?.();
  }

  onMount(() => window.addEventListener("keydown", handleKeyDown));
  onDestroy(() => window.removeEventListener("keydown", handleKeyDown));
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="modal-backdrop" onclick={handleClose}>
    <div
      class="modal-card"
      class:modal-card-wide={safetyTier != null || itemsPreview.length > 0}
      onclick={(e) => e.stopPropagation()}
      role="dialog"
      aria-modal="true"
      aria-labelledby="modal-title"
      tabindex="-1"
    >
      <div class="modal-header">
        <span class="modal-icon" class:icon-danger={mode === "error" || safetyTier === "high_caution" || dangerous} class:icon-safe={safetyTier === "safe_to_purge"}>
          {#if mode === "error"}
            <Icon name="warning" size={18} />
          {:else if safetyTier === "safe_to_purge"}
            <Icon name="hygiene" size={18} />
          {:else if safetyTier === "high_caution"}
            <Icon name="warning" size={18} />
          {:else if dangerous}
            <Icon name="trash" size={18} />
          {:else}
            <Icon name="info" size={18} />
          {/if}
        </span>
        <h3 id="modal-title" class="modal-title">{title}</h3>
        <button class="modal-close-btn" onclick={handleClose} aria-label="Close">
          <Icon name="close" size={14} />
        </button>
      </div>

      <div class="modal-body">
        {#if safetyTier}
          <div
            class="safety-assessment-box"
            class:safety-safe={safetyTier === "safe_to_purge"}
            class:safety-review={safetyTier === "review_contents"}
            class:safety-caution={safetyTier === "high_caution"}
          >
            <div class="safety-badge-row">
              <span class="safety-badge">
                {#if safetyTier === "safe_to_purge"}
                  🟢 Safe to Purge
                {:else if safetyTier === "high_caution"}
                  🔴 High Caution
                {:else}
                  🟡 Review Before Trashing
                {/if}
              </span>
              {#if safetyHeadline}
                <span class="safety-headline">{safetyHeadline}</span>
              {/if}
            </div>
            {#if safetyExplanation}
              <div class="safety-explanation">{safetyExplanation}</div>
            {/if}
          </div>
        {/if}

        <p class="modal-message">{message}</p>

        {#if itemsPreview && itemsPreview.length > 0}
          <div class="modal-items-preview">
            <div class="items-preview-title">Files to be moved to Trash ({itemsPreview.length}):</div>
            <div class="items-preview-list">
              {#each itemsPreview.slice(0, 6) as item}
                <div class="item-preview-row">
                  <span class="item-preview-name" title={item.name}>{item.name}</span>
                  {#if item.size}
                    <span class="item-preview-size">{item.size}</span>
                  {/if}
                  {#if item.badge}
                    <span class="item-preview-badge">{item.badge}</span>
                  {/if}
                </div>
              {/each}
              {#if itemsPreview.length > 6}
                <div class="items-preview-more">+ {itemsPreview.length - 6} more files</div>
              {/if}
            </div>
          </div>
        {/if}

        <div class="macos-trash-guarantee">
          <span class="guarantee-icon"><Icon name="shield" size={15} /></span>
          <span class="guarantee-text">
            {reassuranceNote || "Items are placed into macOS Trash so you can easily restore them anytime from your Dock. None of your active apps are affected."}
          </span>
        </div>
      </div>

      <div class="modal-footer">
        {#if mode === "error"}
          <button class="btn-dismiss" onclick={handleClose}>{confirmLabel}</button>
        {:else}
          <button class="btn-cancel" onclick={handleClose}>{cancelLabel}</button>
          <button
            class="btn-confirm"
            class:btn-danger={dangerous && safetyTier !== "safe_to_purge"}
            class:btn-safe={safetyTier === "safe_to_purge"}
            onclick={() => { onConfirm?.(); onClose?.(); }}
          >
            {confirmLabel}
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.58);
    backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 99999;
  }

  .modal-card {
    background: var(--fp-surface-elevated, rgba(18, 22, 36, 0.98));
    border: 1px solid var(--fp-border-highlight, rgba(255, 255, 255, 0.14));
    border-radius: 14px;
    width: 420px;
    max-width: 90vw;
    box-shadow: var(--fp-shadow-modal, 0 24px 60px rgba(0, 0, 0, 0.75));
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: modalIn 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes modalIn {
    from { opacity: 0; transform: scale(0.95) translateY(8px); }
    to   { opacity: 1; transform: scale(1) translateY(0); }
  }

  .modal-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface, rgba(15, 23, 42, 0.8));
  }

  .modal-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    color: var(--fp-accent-text, var(--fp-accent));
  }
  .modal-icon.icon-danger { color: var(--fp-red, #ef4444); }
  .modal-icon.icon-safe { color: var(--fp-green, #22c55e); }

  .modal-title {
    flex: 1;
    font-size: 14px;
    font-weight: 700;
    color: var(--fp-text-strong, #f8fafc);
    margin: 0;
  }

  .modal-close-btn {
    background: none;
    border: none;
    color: var(--fp-text-muted, #64748b);
    cursor: pointer;
    padding: 4px 6px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
  }
  .modal-close-btn:hover { color: var(--fp-text-strong, #fff); background: var(--fp-surface2); }

  .modal-body {
    padding: 16px 20px;
  }

  .modal-message {
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text, #cbd5e1);
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px;
    border-top: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    background: var(--fp-surface2, rgba(30, 41, 59, 0.4));
  }

  .btn-cancel {
    background: var(--fp-surface, rgba(255, 255, 255, 0.06));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text, #cbd5e1);
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-cancel:hover { background: var(--fp-surface2); color: var(--fp-text-strong); }

  .btn-confirm {
    background: var(--fp-accent, #6366f1);
    border: none;
    color: #fff;
    font-weight: 600;
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    transition: opacity 0.15s;
  }
  .btn-confirm:hover { opacity: 0.88; }

  .btn-confirm.btn-danger {
    background: var(--fp-red, #dc2626);
  }

  .btn-confirm.btn-safe {
    background: var(--fp-green, #16a34a);
    box-shadow: 0 0 12px rgba(22, 163, 74, 0.35);
  }

  .modal-card.modal-card-wide {
    width: 480px;
  }

  /* Safety Assessment Banner */
  .safety-assessment-box {
    margin-bottom: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.1));
  }

  .safety-safe {
    background: rgba(22, 163, 74, 0.08);
    border-color: rgba(22, 163, 74, 0.28);
  }

  .safety-review {
    background: rgba(217, 119, 6, 0.08);
    border-color: rgba(217, 119, 6, 0.28);
  }

  .safety-caution {
    background: rgba(220, 38, 38, 0.08);
    border-color: rgba(220, 38, 38, 0.28);
  }

  .safety-badge-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }

  .safety-badge {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 7px;
    border-radius: 4px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
  }

  .safety-safe .safety-badge {
    background: rgba(22, 163, 74, 0.18);
    color: var(--fp-green, #22c55e);
  }

  .safety-review .safety-badge {
    background: rgba(217, 119, 6, 0.18);
    color: var(--fp-yellow, #f59e0b);
  }

  .safety-caution .safety-badge {
    background: rgba(220, 38, 38, 0.18);
    color: var(--fp-red, #ef4444);
  }

  .safety-headline {
    font-size: 12px;
    font-weight: 600;
    color: var(--fp-text-strong, #f1f5f9);
  }

  .safety-explanation {
    font-size: 11px;
    line-height: 1.45;
    color: var(--fp-text-muted, #94a3b8);
  }

  /* macOS Trash Guarantee */
  .macos-trash-guarantee {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 12px;
    padding: 8px 10px;
    border-radius: 6px;
    background: rgba(99, 102, 241, 0.08);
    border: 1px solid rgba(99, 102, 241, 0.22);
  }

  .guarantee-icon {
    display: inline-flex;
    align-items: center;
    color: var(--fp-accent-text, var(--fp-accent));
    flex-shrink: 0;
    margin-top: 1px;
  }

  .guarantee-text {
    font-size: 11px;
    line-height: 1.4;
    color: var(--fp-accent-text, #a5b4fc);
  }

  /* Items preview list */
  .modal-items-preview {
    margin-top: 12px;
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.08));
    border-radius: 6px;
    background: var(--fp-surface2, rgba(0, 0, 0, 0.25));
    padding: 8px;
    max-height: 140px;
    overflow-y: auto;
  }

  .items-preview-title {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--fp-text-muted, #94a3b8);
    margin-bottom: 6px;
  }

  .items-preview-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .item-preview-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    padding: 3px 6px;
    border-radius: 4px;
    background: var(--fp-surface, rgba(255, 255, 255, 0.03));
  }

  .item-preview-name {
    color: var(--fp-text, #e2e8f0);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 260px;
  }

  .item-preview-size {
    color: var(--fp-text-muted, #94a3b8);
    font-variant-numeric: tabular-nums;
    font-size: 10px;
    margin-left: 6px;
  }

  .item-preview-badge {
    font-size: 9px;
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--fp-surface2, rgba(255, 255, 255, 0.08));
    color: var(--fp-accent-text, #a5b4fc);
    margin-left: 6px;
  }

  .items-preview-more {
    font-size: 10px;
    color: var(--fp-text-muted, #94a3b8);
    text-align: center;
    padding-top: 4px;
  }

  .btn-dismiss {
    background: var(--fp-surface, rgba(255, 255, 255, 0.08));
    border: 1px solid var(--fp-border, rgba(255, 255, 255, 0.12));
    color: var(--fp-text-strong, #f1f5f9);
    font-weight: 600;
    padding: 6px 14px;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    transition: all 0.15s;
  }
  .btn-dismiss:hover { background: var(--fp-surface2); }

  @media (prefers-reduced-motion: reduce) {
    .modal-card {
      animation: none !important;
    }
  }
</style>
