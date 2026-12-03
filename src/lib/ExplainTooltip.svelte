<script lang="ts">
  import { onMount, onDestroy, type Snippet } from "svelte";
  import FlashInfographic from "./FlashInfographic.svelte";

  let {
    title,
    what,
    why,
    analogy = null,
    badge = "Hardware Concept",
    align = "center",
    infographic = null,
    children,
  }: {
    title: string;
    what: string;
    why: string;
    analogy?: string | null;
    badge?: string;
    align?: "left" | "center" | "right";
    infographic?: "quantum_tunneling" | "trapped_electrons" | "charge_pump" | "tlc_levels" | "bunnie_huang" | null;
    children?: Snippet;
  } = $props();

  let visible = $state(false);
  let triggerEl = $state<HTMLElement>();
  let popoverEl = $state<HTMLElement>();
  let closeTimer: ReturnType<typeof setTimeout> | null = null;

  let coords = $state({
    top: 0,
    left: 0,
    arrowLeft: 24,
    positionAbove: true,
  });

  // Action: Portals the element directly into document.body to escape all parent stacking contexts
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        if (node.parentNode) {
          node.parentNode.removeChild(node);
        }
      }
    };
  }

  function calculatePosition() {
    if (!triggerEl) return;
    const triggerRect = triggerEl.getBoundingClientRect();
    const isInfographic = !!infographic;
    const targetWidth = isInfographic
      ? Math.min(460, window.innerWidth - 32)
      : Math.min(340, window.innerWidth - 32);

    // Default or measured height of the popover
    const popoverHeight = popoverEl ? popoverEl.offsetHeight : (isInfographic ? 420 : 250);

    const spaceAbove = triggerRect.top;
    const spaceBelow = window.innerHeight - triggerRect.bottom;

    // Prefer above if there is enough room, or if there is substantially more room above
    const placeAbove = spaceAbove >= popoverHeight + 16 || (spaceAbove > spaceBelow && spaceAbove > 220);

    let top: number;
    if (placeAbove) {
      top = triggerRect.top - popoverHeight - 10;
      if (top < 12) top = 12; // clamp to viewport top
    } else {
      top = triggerRect.bottom + 10;
      if (top + popoverHeight > window.innerHeight - 12) {
        top = Math.max(12, window.innerHeight - popoverHeight - 12);
      }
    }

    // Horizontal placement
    let left: number;
    if (align === "left") {
      left = triggerRect.left;
    } else if (align === "right") {
      left = triggerRect.right - targetWidth;
    } else {
      left = triggerRect.left + triggerRect.width / 2 - targetWidth / 2;
    }

    // Clamp horizontally to viewport bounds with 16px safety margin
    const minLeft = 16;
    const maxLeft = Math.max(16, window.innerWidth - targetWidth - 16);
    left = Math.max(minLeft, Math.min(left, maxLeft));

    // Pointer arrow offset relative to popover to point directly at trigger center
    const triggerCenter = triggerRect.left + triggerRect.width / 2;
    const arrowLeft = Math.max(18, Math.min(triggerCenter - left, targetWidth - 18));

    coords = {
      top,
      left,
      arrowLeft,
      positionAbove: placeAbove,
    };
  }

  function show() {
    if (closeTimer) {
      clearTimeout(closeTimer);
      closeTimer = null;
    }
    calculatePosition();
    visible = true;

    // Re-check on next frame after mounting in DOM to measure exact content height
    requestAnimationFrame(() => {
      calculatePosition();
    });
  }

  function hide() {
    if (closeTimer) clearTimeout(closeTimer);
    closeTimer = setTimeout(() => {
      visible = false;
    }, 140);
  }

  function cancelHide() {
    if (closeTimer) {
      clearTimeout(closeTimer);
      closeTimer = null;
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Escape" && visible) {
      visible = false;
      if (closeTimer) clearTimeout(closeTimer);
    }
  }

  function handleScrollOrResize() {
    if (visible) {
      calculatePosition();
    }
  }

  onMount(() => {
    window.addEventListener("scroll", handleScrollOrResize, true);
    window.addEventListener("resize", handleScrollOrResize);
    window.addEventListener("keydown", handleKeyDown);
  });

  onDestroy(() => {
    if (closeTimer) clearTimeout(closeTimer);
    window.removeEventListener("scroll", handleScrollOrResize, true);
    window.removeEventListener("resize", handleScrollOrResize);
    window.removeEventListener("keydown", handleKeyDown);
  });
</script>

<span
  class="explain-trigger-wrap"
  bind:this={triggerEl}
  onmouseenter={show}
  onmouseleave={hide}
  onfocusin={show}
  onfocusout={hide}
  tabindex="0"
  role="button"
  aria-label="{title} explainer"
>
  <span class="explain-text">
    {#if children}
      {@render children()}
    {:else}
      {title}
    {/if}
  </span>
  <span class="info-pill" aria-hidden="true">ⓘ</span>
</span>

{#if visible}
  <div
    use:portal
    bind:this={popoverEl}
    class="explain-popover"
    class:above={coords.positionAbove}
    class:below={!coords.positionAbove}
    class:has-infographic={!!infographic}
    style="top: {coords.top}px; left: {coords.left}px;"
    onmouseenter={cancelHide}
    onmouseleave={hide}
    role="tooltip"
  >
    <!-- Directional arrow pointing to trigger -->
    <div
      class="popover-arrow"
      style="left: {coords.arrowLeft}px;"
    ></div>

    <div class="popover-header">
      <span class="popover-badge">{badge}</span>
      <span class="popover-title">{title}</span>
    </div>

    {#if infographic}
      <div class="popover-infographic">
        <FlashInfographic type={infographic} compact={true} />
      </div>
    {/if}

    <div class="popover-section">
      <span class="section-label">📖 What It Is</span>
      <p class="section-text">{what}</p>
    </div>

    <div class="popover-section">
      <span class="section-label">💡 Why It Matters to You</span>
      <p class="section-text">{why}</p>
    </div>

    {#if analogy}
      <div class="popover-section analogy-box">
        <span class="section-label">🏎️ Real-World Analogy</span>
        <p class="section-text">{analogy}</p>
      </div>
    {/if}
  </div>
{/if}

<style>
  .explain-trigger-wrap {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    position: relative;
    cursor: help;
    outline: none;
    border-radius: 4px;
  }

  .explain-trigger-wrap:focus-visible {
    box-shadow: 0 0 0 2px var(--flashpulse-accent);
  }

  .explain-text {
    border-bottom: 1px dotted rgba(255, 255, 255, 0.35);
    transition: border-color 0.15s, color 0.15s;
  }

  .explain-trigger-wrap:hover .explain-text {
    border-bottom-color: var(--flashpulse-accent);
    color: #fff;
  }

  .info-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: rgba(99, 102, 241, 0.2);
    color: #a5b4fc;
    font-size: 10px;
    font-weight: 700;
    line-height: 1;
    transition: all 0.15s;
    user-select: none;
  }

  .explain-trigger-wrap:hover .info-pill {
    background: var(--flashpulse-accent);
    color: #fff;
    transform: scale(1.15);
  }

  /* Popover Floating Overlay */
  .explain-popover {
    position: fixed;
    z-index: 999999;
    width: 340px;
    background: rgba(14, 18, 30, 0.98);
    border: 1px solid rgba(99, 102, 241, 0.45);
    border-radius: 12px;
    padding: 14px 16px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.88), 0 0 28px rgba(99, 102, 241, 0.22);
    backdrop-filter: blur(28px);
    -webkit-backdrop-filter: blur(28px);
    pointer-events: auto;
    animation: popoverFadeIn 0.15s cubic-bezier(0.16, 1, 0.3, 1);
    text-align: left;
    white-space: normal;
    font-weight: 400;
    max-height: calc(100vh - 24px);
    overflow-y: auto;
    user-select: text;
    -webkit-user-select: text;
  }

  .explain-popover.has-infographic {
    width: 460px;
    max-width: calc(100vw - 32px);
  }

  .popover-infographic {
    margin: 8px 0 10px 0;
  }

  /* Arrow Diamond */
  .popover-arrow {
    position: absolute;
    width: 10px;
    height: 10px;
    background: rgba(14, 18, 30, 0.98);
    transform: rotate(45deg);
    pointer-events: none;
  }

  .explain-popover.above .popover-arrow {
    bottom: -6px;
    border-right: 1px solid rgba(99, 102, 241, 0.45);
    border-bottom: 1px solid rgba(99, 102, 241, 0.45);
  }

  .explain-popover.below .popover-arrow {
    top: -6px;
    border-left: 1px solid rgba(99, 102, 241, 0.45);
    border-top: 1px solid rgba(99, 102, 241, 0.45);
  }

  @keyframes popoverFadeIn {
    from {
      opacity: 0;
      transform: scale(0.97) translateY(2px);
    }
    to {
      opacity: 1;
      transform: scale(1) translateY(0);
    }
  }

  .popover-header {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-bottom: 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    padding-bottom: 8px;
  }

  .popover-badge {
    align-self: flex-start;
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(99, 102, 241, 0.2);
    color: #a5b4fc;
    border: 1px solid rgba(99, 102, 241, 0.3);
  }

  .popover-title {
    font-size: 13px;
    font-weight: 700;
    color: #fff;
    letter-spacing: -0.01em;
  }

  .popover-section {
    margin-top: 8px;
  }

  .section-label {
    display: block;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #94a3b8;
    margin-bottom: 3px;
  }

  .section-text {
    font-size: 12px;
    line-height: 1.45;
    color: #e2e8f0;
    margin: 0;
  }

  .analogy-box {
    margin-top: 10px;
    padding: 8px 10px;
    background: rgba(255, 255, 255, 0.04);
    border-radius: 8px;
    border-left: 3px solid #6366f1;
  }

  .analogy-box .section-text {
    color: #cbd5e1;
    font-style: italic;
  }

  @media (prefers-reduced-motion: reduce) {
    .explain-popover {
      animation: none !important;
    }
  }
</style>
