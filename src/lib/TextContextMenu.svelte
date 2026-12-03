<script lang="ts">
  import { onMount } from "svelte";

  let visible = $state(false);
  let x = $state(0);
  let y = $state(0);
  let selectedText = $state("");
  let toastVisible = $state(false);
  let toastMessage = $state("Copied to clipboard");
  let toastTimeout: any = null;

  function showToast(msg: string) {
    toastMessage = msg;
    toastVisible = true;
    if (toastTimeout) clearTimeout(toastTimeout);
    toastTimeout = setTimeout(() => {
      toastVisible = false;
    }, 1800);
  }

  async function copySelection() {
    if (!selectedText) return;
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(selectedText);
      } else {
        document.execCommand("copy");
      }
      showToast("✓ Copied to clipboard");
    } catch {
      // Fallback
      document.execCommand("copy");
      showToast("✓ Copied to clipboard");
    }
    visible = false;
  }

  function selectAll() {
    visible = false;
    document.execCommand("selectAll");
  }

  onMount(() => {
    function handleContextMenu(e: MouseEvent) {
      // Don't override context menus that have already called stopPropagation (e.g. Treemap canvas)
      if (e.defaultPrevented) return;

      const sel = window.getSelection();
      let text = sel?.toString().trim() || "";

      // If user right-clicks without selection, see if they right-clicked on text
      if (!text) {
        const target = e.target as HTMLElement | null;
        if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) {
          // Let standard browser input context menu work
          return;
        }

        // Auto-select word or path token under cursor
        try {
          if (document.caretRangeFromPoint) {
            const range = document.caretRangeFromPoint(e.clientX, e.clientY);
            if (range && range.startContainer.nodeType === Node.TEXT_NODE) {
              const textContent = range.startContainer.textContent || "";
              const offset = range.startOffset;
              let start = offset;
              while (start > 0 && !/\s/.test(textContent[start - 1])) {
                start--;
              }
              let end = offset;
              while (end < textContent.length && !/\s/.test(textContent[end])) {
                end++;
              }
              if (end > start) {
                const wordRange = document.createRange();
                wordRange.setStart(range.startContainer, start);
                wordRange.setEnd(range.startContainer, end);
                sel?.removeAllRanges();
                sel?.addRange(wordRange);
                text = sel?.toString().trim() || "";
              }
            }
          }
        } catch {
          // Fallback
        }
      }

      if (text && text.length > 0) {
        e.preventDefault();
        selectedText = text;

        // Viewport bounds checking
        const menuWidth = 180;
        const menuHeight = 90;
        let menuX = e.clientX;
        let menuY = e.clientY;

        if (menuX + menuWidth > window.innerWidth - 12) {
          menuX = window.innerWidth - menuWidth - 12;
        }
        if (menuY + menuHeight > window.innerHeight - 12) {
          menuY = window.innerHeight - menuHeight - 12;
        }

        x = menuX;
        y = menuY;
        visible = true;
      } else {
        visible = false;
      }
    }

    function handleGlobalCopy() {
      const sel = window.getSelection()?.toString().trim();
      if (sel && sel.length > 0) {
        showToast("✓ Copied to clipboard");
      }
    }

    function handleWindowClick(e: MouseEvent) {
      if (visible) {
        const target = e.target as HTMLElement | null;
        if (!target?.closest(".text-ctx-menu")) {
          visible = false;
        }
      }
    }

    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape" && visible) {
        visible = false;
      }
    }

    window.addEventListener("contextmenu", handleContextMenu);
    window.addEventListener("click", handleWindowClick);
    window.addEventListener("keydown", handleKeyDown);
    document.addEventListener("copy", handleGlobalCopy);

    return () => {
      window.removeEventListener("contextmenu", handleContextMenu);
      window.removeEventListener("click", handleWindowClick);
      window.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("copy", handleGlobalCopy);
      if (toastTimeout) clearTimeout(toastTimeout);
    };
  });
</script>

{#if visible}
  <div
    class="text-ctx-menu"
    style="left: {x}px; top: {y}px;"
    role="menu"
    tabindex="-1"
  >
    <button class="ctx-item" onclick={copySelection} role="menuitem">
      <span class="ctx-icon">📋</span>
      <span class="ctx-label">Copy</span>
      <kbd class="ctx-shortcut">⌘C</kbd>
    </button>
    <div class="ctx-divider"></div>
    <button class="ctx-item" onclick={selectAll} role="menuitem">
      <span class="ctx-icon">⬚</span>
      <span class="ctx-label">Select All</span>
      <kbd class="ctx-shortcut">⌘A</kbd>
    </button>
  </div>
{/if}

{#if toastVisible}
  <div class="copy-toast" role="status" aria-live="polite">
    <span class="toast-icon">📋</span>
    <span class="toast-text">{toastMessage}</span>
  </div>
{/if}

<style>
  .text-ctx-menu {
    position: fixed;
    z-index: 9999999;
    min-width: 175px;
    background: rgba(18, 22, 38, 0.94);
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 10px;
    padding: 5px;
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.75), 0 0 20px rgba(99, 102, 241, 0.25);
    backdrop-filter: blur(24px);
    -webkit-backdrop-filter: blur(24px);
    user-select: none;
    -webkit-user-select: none;
    animation: ctxFadeIn 0.1s ease-out;
  }

  @keyframes ctxFadeIn {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  .ctx-item {
    display: flex;
    align-items: center;
    width: 100%;
    padding: 6px 10px;
    border: none;
    background: transparent;
    border-radius: 6px;
    color: #f1f5f9;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    transition: background 0.1s ease, color 0.1s ease;
  }

  .ctx-item:hover {
    background: rgba(99, 102, 241, 0.35);
    color: #ffffff;
  }

  .ctx-icon {
    font-size: 13px;
    margin-right: 8px;
    line-height: 1;
  }

  .ctx-label {
    flex: 1;
  }

  .ctx-shortcut {
    font-size: 10px;
    color: #94a3b8;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 4px;
    padding: 1px 5px;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", sans-serif;
  }

  .ctx-item:hover .ctx-shortcut {
    color: #ffffff;
    border-color: rgba(255, 255, 255, 0.25);
  }

  .ctx-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.08);
    margin: 4px 0;
  }

  /* Toast Notification */
  .copy-toast {
    position: fixed;
    bottom: 24px;
    right: 24px;
    z-index: 99999999;
    display: flex;
    align-items: center;
    gap: 8px;
    background: rgba(15, 23, 42, 0.92);
    border: 1px solid rgba(34, 197, 94, 0.45);
    border-radius: 9999px;
    padding: 8px 16px;
    color: #f8fafc;
    font-size: 12px;
    font-weight: 600;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.6), 0 0 16px rgba(34, 197, 94, 0.25);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    pointer-events: none;
    animation: toastSlideIn 0.2s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .toast-icon {
    font-size: 14px;
    line-height: 1;
  }

  @keyframes toastSlideIn {
    from {
      opacity: 0;
      transform: translateY(12px) scale(0.95);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }
</style>
