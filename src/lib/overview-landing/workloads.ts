export const workloads = [
  { name: "4K 60fps Video", target: 50 },
  { name: "8K RAW Cinema", target: 800 },
  { name: "Photo Bursts", target: 100 },
  { name: "Daily Backups", target: 10 },
];

export function meetsWorkloadTarget(writeSpeed: number, target: number): boolean {
  return writeSpeed >= target;
}
