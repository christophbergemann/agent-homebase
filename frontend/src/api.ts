import type {
  CreateRunInput,
  Health,
  ProviderSettings,
  ProviderUpdate,
  Run,
  RunList,
  TestResult,
} from "./types";

const API_BASE = import.meta.env.VITE_API_BASE ?? "/api";

export class ApiError extends Error {
  status: number;
  code?: string;

  constructor(message: string, status: number, code?: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  if (init?.body && !headers.has("content-type")) {
    headers.set("content-type", "application/json");
  }
  const response = await fetch(`${API_BASE}${path}`, { ...init, headers });
  if (!response.ok) {
    let message = response.statusText || `Request failed (${response.status})`;
    let code: string | undefined;
    try {
      const body = (await response.json()) as {
        error?: { message?: string; code?: string };
      };
      if (body.error?.message) message = body.error.message;
      code = body.error?.code;
    } catch {
      // Non-JSON error body.
    }
    throw new ApiError(message, response.status, code);
  }
  if (response.status === 204) return undefined as T;
  const contentType = response.headers.get("content-type") ?? "";
  if (contentType.includes("application/json")) {
    return (await response.json()) as T;
  }
  return (await response.text()) as T;
}

function artifactPath(path: string): string {
  return path
    .split("/")
    .filter(Boolean)
    .map((segment) => encodeURIComponent(segment))
    .join("/");
}

export const api = {
  health: () => request<Health>("/health"),

  getProvider: () => request<ProviderSettings>("/settings/provider"),

  saveProvider: (input: ProviderUpdate) =>
    request<ProviderSettings>("/settings/provider", {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  testProvider: () =>
    request<TestResult>("/settings/provider/test", { method: "POST" }),

  listRuns: (status?: string) => {
    const params = new URLSearchParams();
    if (status) params.set("status", status);
    const query = params.toString();
    return request<RunList>(`/runs${query ? `?${query}` : ""}`);
  },

  getRun: (id: string) => request<Run>(`/runs/${encodeURIComponent(id)}`),

  createRun: (input: CreateRunInput) =>
    request<Run>("/runs", { method: "POST", body: JSON.stringify(input) }),

  cancelRun: (id: string) =>
    request<Run>(`/runs/${encodeURIComponent(id)}/cancel`, { method: "POST" }),

  deleteRun: (id: string) =>
    request<void>(`/runs/${encodeURIComponent(id)}`, { method: "DELETE" }),

  getLogs: (id: string) =>
    request<string>(`/runs/${encodeURIComponent(id)}/logs`),

  getArtifactText: (runId: string, path: string) =>
    request<string>(
      `/runs/${encodeURIComponent(runId)}/artifacts/${artifactPath(path)}`,
    ),

  artifactUrl: (runId: string, path: string) =>
    `${API_BASE}/runs/${encodeURIComponent(runId)}/artifacts/${artifactPath(path)}`,
};
