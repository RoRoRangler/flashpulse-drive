import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";

// Global text selection copy fallback (Cmd+C / Ctrl+C)
window.addEventListener("keydown", async (e: KeyboardEvent) => {
  if ((e.metaKey || e.ctrlKey) && e.key && e.key.toLowerCase() === "c") {
    const selection = window.getSelection()?.toString();
    if (selection && selection.length > 0) {
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          await navigator.clipboard.writeText(selection);
        }
      } catch {
        try {
          document.execCommand("copy");
        } catch {}
      }
    }
  }
});

// Ensure native copy events populate the clipboard
document.addEventListener("copy", (e: ClipboardEvent) => {
  const selection = window.getSelection()?.toString();
  if (selection && selection.length > 0 && e.clipboardData) {
    e.clipboardData.setData("text/plain", selection);
  }
});

async function bootstrap() {
  if (
    import.meta.env.DEV &&
    typeof window !== "undefined" &&
    !(window as any).__TAURI_INTERNALS__
  ) {
    await import("./lib/browserMock");
  }

  return mount(App, {
    target: document.getElementById("app")!,
  });
}

export default bootstrap();
