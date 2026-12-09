export type ProviderId = "typesafe" | "subq" | "cloudflare_clef" | "custom";

interface ProviderOption {
  id: ProviderId;
  name: string;
  shortName: string;
  badge: string;
  defaultEndpoint: string;
  requiresCustomEndpoint: boolean;
  keyPlaceholder: string;
  endpointPlaceholder: string;
  description: string;
}

export const PROVIDER_OPTIONS: ProviderOption[] = [
  {
    id: "typesafe",
    name: "TypeSafe JEV System One",
    shortName: "TypeSafe JEV",
    badge: "Preset",
    defaultEndpoint: "https://api.typesafe.ai/v1/systemone",
    requiresCustomEndpoint: false,
    keyPlaceholder: "Paste TypeSafe JEV API Key (ts_live_...)",
    endpointPlaceholder: "https://api.typesafe.ai/v1/systemone",
    description: "Typed low-latency silicon endurance & cluster geometry advisor.",
  },
  {
    id: "subq",
    name: "SubQ (subq.ai)",
    shortName: "SubQ",
    badge: "Preset",
    defaultEndpoint: "https://api.subq.ai/v1/evaluate",
    requiresCustomEndpoint: false,
    keyPlaceholder: "Paste SubQ API Key (subq_...)",
    endpointPlaceholder: "https://api.subq.ai/v1/evaluate",
    description: "Structured decision model triage via subq.ai.",
  },
  {
    id: "cloudflare_clef",
    name: "Cloudflare Clef",
    shortName: "Cloudflare Clef",
    badge: "Worker",
    defaultEndpoint: "",
    requiresCustomEndpoint: true,
    keyPlaceholder: "Paste Clef / Worker Bearer Token",
    endpointPlaceholder: "https://your-clef-worker.workers.dev/evaluate",
    description: "Route telemetry verdicts through your own Cloudflare Clef Worker.",
  },
  {
    id: "custom",
    name: "Custom HTTPS Endpoint",
    shortName: "Custom HTTPS",
    badge: "Custom",
    defaultEndpoint: "",
    requiresCustomEndpoint: true,
    keyPlaceholder: "Paste Bearer / API Key for custom endpoint",
    endpointPlaceholder: "https://decision-api.yourdomain.com/v1/triage",
    description: "Any private or team-hosted HTTPS decision endpoint.",
  },
];

export function isValidProviderId(id: string | undefined): id is ProviderId {
  return (
    id === "typesafe" ||
    id === "subq" ||
    id === "cloudflare_clef" ||
    id === "custom"
  );
}

export function formatJson(value: unknown) {
  return JSON.stringify(value, null, 2);
}

export function confidencePercent(confidence: number) {
  return Math.round(confidence * 100);
}

export function sourceIcon(source: string) {
  return source.toLowerCase().includes("local") ? "cpu" : "globe";
}
