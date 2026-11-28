export type RunStatus =
  | "queued"
  | "preparing"
  | "starting"
  | "running"
  | "cancelling"
  | "succeeded"
  | "failed"
  | "cancelled";

export const ACTIVE_STATUSES: RunStatus[] = [
  "queued",
  "preparing",
  "starting",
  "running",
  "cancelling",
];

export const TERMINAL_STATUSES: RunStatus[] = ["succeeded", "failed", "cancelled"];

export function isActiveStatus(status: RunStatus): boolean {
  return ACTIVE_STATUSES.includes(status);
}

export interface Health {
  status: "ok" | "degraded";
  version: string;
  docker: {
    connected: boolean;
    image: string;
    imagePresent: boolean;
  };
}

export interface ProviderSettings {
  baseUrl: string | null;
  model: string | null;
  hasApiKey: boolean;
  apiKeyHint: string | null;
  updatedAt: string | null;
  configured: boolean;
}

export interface ProviderUpdate {
  baseUrl: string;
  model: string;
  apiKey?: string;
}

export interface TestResult {
  ok: boolean;
  latencyMs: number;
  status?: number;
  error?: string;
}

export interface RunEvent {
  id: number;
  kind: string;
  message: string;
  createdAt: string;
}

export interface Artifact {
  relativePath: string;
  sizeBytes: number;
  sha256: string;
  skipped: boolean;
}

export interface Run {
  id: string;
  prompt: string;
  model: string;
  status: RunStatus;
  exitCode: number | null;
  error: string | null;
  createdAt: string;
  startedAt: string | null;
  finishedAt: string | null;
  events?: RunEvent[];
  artifacts?: Artifact[];
}

export interface RunList {
  items: Run[];
  total: number;
}

export interface CreateRunInput {
  prompt: string;
  model?: string;
}

export interface ArtifactText {
  path: string;
  content: string;
}
