import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 5183 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "safari13",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    rollupOptions: {
      output: {
        onlyExplicitManualChunks: true,
        manualChunks(id) {
          if (id.includes("/node_modules/zrender/")) return "chart-renderer";
          if (id.includes("/node_modules/echarts/")) return "charts";
          if (id.includes("/node_modules/svelte/")) return "svelte";
          if (id.includes("/src/lib/ui/")) return "controls";
          if (/\/(HealthDashboard|FormatSweepLab|ContinuousStressTest|FlashDiagnostics)\.svelte/.test(id)) return "drive-labs";
          if (/\/(ResearchLibraryModal|RetroMuseumModal|RetroDriveLoader|DielectricEvidenceModal|retroStorageData)\./.test(id)) return "reference-library";
        },
      },
    },
  },
});
