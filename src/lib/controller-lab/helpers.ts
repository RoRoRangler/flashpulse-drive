import type { ArrheniusRetentionResult } from "../types";

export const labTabs = [
  { id: "teardown", label: "🔬 Anatomical Teardown" },
  { id: "archetypes", label: "🛡️ 6 Creative Archetypes" },
  { id: "wear_leveling", label: "🔄 Wear-Leveling Matrix" },
  { id: "heritage", label: "📜 Silicon Heritage (30yr)" },
  { id: "arrhenius", label: "⏳ Arrhenius Decay" },
  { id: "ispp", label: "📈 ISPP Jitter" },
  { id: "entropy", label: "⚡ Quantum TRNG" },
  { id: "hsm", label: "🔐 Ghost HSM" },
  { id: "chameleon", label: "🦎 Chameleon Drive" },
] as const;

export type LabTab = (typeof labTabs)[number]["id"];

export function formatFahrenheit(celsius: number) {
  return (celsius * 9 / 5 + 32).toFixed(0);
}

export function formatRetention(result: ArrheniusRetentionResult) {
  return result.estimated_retention_years >= 1
    ? result.estimated_retention_years.toFixed(1) + " Years"
    : result.estimated_retention_days.toFixed(0) + " Days";
}
