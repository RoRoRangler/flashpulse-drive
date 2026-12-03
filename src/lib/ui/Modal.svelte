<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    open = false,
    title,
    subtitle,
    maxWidth = "560px",
    onClose,
    children,
    footer,
  }: {
    open: boolean;
    title: string;
    subtitle?: string;
    maxWidth?: string;
    onClose: () => void;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  const uid = Math.random().toString(36).slice(2, 9);
  const titleId = `fp-modal-title-${uid}`;
  const subtitleId = `fp-modal-subtitle-${uid}`;

  function handleKeyDown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if open}
  <div class="fp-modal-layer">
    <button
      type="button"
      class="fp-modal-backdrop"
      aria-label="Close {title}"
      onclick={onClose}
    ></button>

    <div
      class="fp-modal-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      aria-describedby={subtitle ? subtitleId : undefined}
      style="max-width: {maxWidth};"
    >
      <header class="fp-modal-header">
        <div class="fp-modal-heading">
          <h2 id={titleId} class="fp-modal-title">{title}</h2>
          {#if subtitle}
            <p id={subtitleId} class="fp-modal-subtitle">{subtitle}</p>
          {/if}
        </div>
        <button
          type="button"
          class="fp-modal-close"
          aria-label="Close modal"
          title="Close (Esc)"
          onclick={onClose}
        >
          <Icon name="close" size={14} />
        </button>
      </header>

      <div class="fp-modal-body">
        {@render children()}
      </div>

      {#if footer}
        <footer class="fp-modal-footer">
          {@render footer()}
        </footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .fp-modal-layer {
    position: fixed;
    inset: 0;
    z-index: 99990;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }

  .fp-modal-backdrop {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    border: none;
    padding: 0;
    margin: 0;
    background: var(--fp-scrim, rgba(2, 6, 23, 0.56));
    backdrop-filter: blur(10px);
    -webkit-backdrop-filter: blur(10px);
    cursor: default;
    animation: fpModalFadeIn 0.16s ease-out;
  }

  .fp-modal-dialog {
    position: relative;
    z-index: 1;
    width: 100%;
    max-height: calc(100vh - 48px);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--fp-bg-elevated, var(--fp-surface-elevated));
    color: var(--fp-text-primary, var(--fp-text));
    border: 1px solid var(--fp-border-strong, var(--fp-border-highlight));
    border-radius: 14px;
    box-shadow: var(--fp-shadow-modal);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    animation: fpModalScaleIn 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .fp-modal-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 14px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--fp-border);
    background: var(--fp-bg-subtle, var(--fp-surface2));
  }

  .fp-modal-heading {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .fp-modal-title {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
    line-height: 1.3;
    color: var(--fp-text-primary, var(--fp-text-strong));
  }

  .fp-modal-subtitle {
    margin: 0;
    font-size: 12px;
    line-height: 1.4;
    color: var(--fp-text-muted);
  }

  .fp-modal-close {
    flex-shrink: 0;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    border: 1px solid var(--fp-border);
    background: var(--fp-bg-card, var(--fp-surface));
    color: var(--fp-text-muted);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }

  .fp-modal-close:hover {
    color: var(--fp-text-primary, var(--fp-text-strong));
    background: var(--fp-surface-hover, var(--fp-surface2));
    border-color: var(--fp-border-strong, var(--fp-border-highlight));
  }

  .fp-modal-close:focus-visible {
    outline: 2px solid var(--fp-accent);
    outline-offset: 2px;
  }

  .fp-modal-body {
    padding: 18px 20px;
    overflow-y: auto;
    font-size: 13px;
    line-height: 1.55;
    color: var(--fp-text-secondary, var(--fp-text));
  }

  .fp-modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 12px 20px;
    border-top: 1px solid var(--fp-border);
    background: var(--fp-bg-subtle, var(--fp-surface2));
  }

  @keyframes fpModalFadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  @keyframes fpModalScaleIn {
    from {
      opacity: 0;
      transform: scale(0.97) translateY(4px);
    }
    to {
      opacity: 1;
      transform: scale(1) translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .fp-modal-backdrop,
    .fp-modal-dialog {
      animation: none !important;
    }
  }
</style>
