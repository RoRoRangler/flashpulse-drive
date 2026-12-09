import { mechanics, type HistoricalMechanic } from "../retroStorageData";

export type MuseumCategory = "all" | "early" | "magnetic" | "hybrid" | "enterprise";

export function mechanicsForCategory(category: MuseumCategory) {
  if (category === "all") return mechanics;
  return mechanics.filter(era =>
    era.category === category || (category === "magnetic" && era.category === "optical")
  );
}

export function accessLatency(era: HistoricalMechanic) {
  if (era.rpmOrSpeed.includes("0 RPM")) return "6 μs";
  if (era.year < 1970) return "600 ms";
  if (era.year < 2000) return "8.5 ms";
  return "0.1 ms (Cached)";
}
