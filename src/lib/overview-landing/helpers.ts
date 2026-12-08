export function formatRelativeTime(ts: number): string {
  const diffSec = Math.max(1, Math.floor(Date.now() / 1000) - ts);
  if (diffSec < 60) return "Just now";
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
  return `${Math.floor(diffSec / 86400)}d ago`;
}

export function volumeIconName(kind?: string | null): string {
  switch (kind) {
    case "sd_card": return "sd";
    case "usb": return "usb";
    case "external_ssd": return "bolt";
    case "time_machine": return "clock";
    case "network": return "globe";
    case "external": return "drive";
    default: return "monitor";
  }
}

export function getClusterVerdict(kind: string | undefined | null, clusterKb: number | null) {
  if (kind === "internal") return null;
  if (!clusterKb) return { label: "Unknown", color: "gray", desc: "Scan required to read geometry" };
  if (clusterKb >= 128) {
    return {
      label: `${clusterKb >= 1024 ? `${clusterKb / 1024} MB` : `${clusterKb} KB`} — Hardware Aligned`,
      badgeClass: "badge-optimal",
      desc: "Aligned to NAND flash erase blocks for peak physical write speed.",
      actionLabel: "View Performance Lab",
    };
  }
  return {
    label: `${clusterKb} KB — Suboptimal Baseline`,
    badgeClass: "badge-suboptimal",
    desc: "Small clusters force flash controller Read-Modify-Write churn. Reformatting can boost speed up to 2.5× to 34×.",
    actionLabel: "Optimize Cluster Size",
  };
}
