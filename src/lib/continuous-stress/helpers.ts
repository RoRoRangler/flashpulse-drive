import type { StressTestSample } from "../types";

const MAX_TIER_SAMPLES = 500;

export function pushBounded(arr: number[], val: number, maxLen = MAX_TIER_SAMPLES) {
  if (arr.length >= maxLen) {
    arr.shift();
  }
  arr.push(val);
}

export function parseRunIdFromStartResponse(resp: string): number | null {
  const match = resp.match(/Run ID:\s*(\d+)/i);
  if (!match) return null;
  const parsed = Number(match[1]);
  return Number.isFinite(parsed) ? parsed : null;
}

export interface TierStatsData {
  speeds: number[];
  latencies: number[];
  iopsList: number[];
}

export function createInitialTierStats(): Record<string, TierStatsData> {
  return {
    "4k_random": { speeds: [], latencies: [], iopsList: [] },
    "16k_random": { speeds: [], latencies: [], iopsList: [] },
    "1m_seq": { speeds: [], latencies: [], iopsList: [] },
    "16m_seq": { speeds: [], latencies: [], iopsList: [] },
    "64m_seq": { speeds: [], latencies: [], iopsList: [] },
  };
}

export function getTierIdForSample(pt: StressTestSample): string {
  if (pt.chunk_size_bytes <= 8 * 1024) return "4k_random";
  if (pt.chunk_size_bytes <= 64 * 1024) return "16k_random";
  if (pt.chunk_size_bytes <= 4 * 1024 * 1024) return "1m_seq";
  if (pt.chunk_size_bytes <= 32 * 1024 * 1024) return "16m_seq";
  return "64m_seq";
}

export function calculateTierStats(d: TierStatsData | undefined) {
  if (!d || d.speeds.length === 0) {
    return {
      count: 0,
      avg: 0,
      peak: 0,
      avgLatency: 0,
      iops: 0,
    };
  }

  const sorted = [...d.speeds].sort((a, b) => a - b);
  const p95Idx = Math.min(Math.floor(sorted.length * 0.95), sorted.length - 1);
  const peak = sorted[p95Idx];

  const countToUse = sorted.length >= 10 ? p95Idx + 1 : sorted.length;
  const avg = sorted.slice(0, countToUse).reduce((a, b) => a + b, 0) / countToUse;

  const avgLatency = d.latencies.reduce((a, b) => a + b, 0) / d.latencies.length;
  const avgIops = d.iopsList.length ? d.iopsList.reduce((a, b) => a + b, 0) / d.iopsList.length : 0;

  return {
    count: d.speeds.length,
    avg: Math.round(avg * 10) / 10,
    peak: Math.round(peak * 10) / 10,
    avgLatency: Math.round(avgLatency * 10) / 10,
    iops: Math.round(avgIops),
  };
}
