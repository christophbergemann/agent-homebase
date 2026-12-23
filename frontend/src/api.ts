import type {
  CreateSessionInput,
  CreateTurnInput,
  Health,
  ProviderModels,
  ProviderSettings,
  ProviderUpdate,
  QueueSettingsInput,
  QueueStatus,
  Run,
  RunList,
  ScheduledTask,
  ScheduledTaskInput,
  ScheduledTaskList,
  SessionDetail,
  SessionFile,
  SessionFiles,
  SessionList,
  SessionSummary,
  Skill,
  SkillSecretsInput,
  Task,
  TaskInput,
  TaskList,
  TelegramSettings,
  TelegramTestResult,
  TelegramUpdateInput,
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

  listProviderModels: () =>
    request<ProviderModels>("/settings/provider/models"),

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

  listSkills: () => request<Skill[]>("/skills"),

  saveSkillSecrets: (name: string, input: SkillSecretsInput) =>
    request<Skill>(`/skills/${encodeURIComponent(name)}/secrets`, {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  listTasks: () => request<TaskList>("/tasks"),

  createTask: (input: TaskInput) =>
    request<Task>("/tasks", {
      method: "POST",
      body: JSON.stringify(input),
    }),

  updateTask: (id: string, input: TaskInput) =>
    request<Task>(`/tasks/${encodeURIComponent(id)}`, {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  deleteTask: (id: string) =>
    request<void>(`/tasks/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),

  listSchedules: () => request<ScheduledTaskList>("/schedules"),

  createSchedule: (input: ScheduledTaskInput) =>
    request<ScheduledTask>("/schedules", {
      method: "POST",
      body: JSON.stringify(input),
    }),

  updateSchedule: (id: string, input: ScheduledTaskInput) =>
    request<ScheduledTask>(`/schedules/${encodeURIComponent(id)}`, {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  deleteSchedule: (id: string) =>
    request<void>(`/schedules/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),

  runSchedule: (id: string) =>
    request<Run>(`/schedules/${encodeURIComponent(id)}/run`, {
      method: "POST",
    }),

  getTelegram: () => request<TelegramSettings>("/settings/telegram"),

  saveTelegram: (input: TelegramUpdateInput) =>
    request<TelegramSettings>("/settings/telegram", {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  testTelegram: () =>
    request<TelegramTestResult>("/settings/telegram/test", {
      method: "POST",
    }),

  listSessions: () => request<SessionList>("/sessions"),

  createSession: (input: CreateSessionInput) =>
    request<SessionSummary>("/sessions", {
      method: "POST",
      body: JSON.stringify(input),
    }),

  getSession: (id: string) =>
    request<SessionDetail>(`/sessions/${encodeURIComponent(id)}`),

  deleteSession: (id: string) =>
    request<void>(`/sessions/${encodeURIComponent(id)}`, {
      method: "DELETE",
    }),

  createTurn: (sessionId: string, input: CreateTurnInput) =>
    request<Run>(`/sessions/${encodeURIComponent(sessionId)}/turns`, {
      method: "POST",
      body: JSON.stringify(input),
    }),

  listSessionFiles: (sessionId: string) =>
    request<SessionFiles>(`/sessions/${encodeURIComponent(sessionId)}/files`),
  uploadSessionFile: (sessionId: string, file: File) =>
    request<SessionFile>(
      `/sessions/${encodeURIComponent(sessionId)}/files?name=${encodeURIComponent(file.name)}`,
      {
        method: "POST",
        body: file,
        headers: {
          "content-type": file.type || "application/octet-stream",
        },
      },
    ),

  deleteSessionFile: (sessionId: string, name: string) =>
    request<void>(
      `/sessions/${encodeURIComponent(sessionId)}/files/${encodeURIComponent(name)}`,
      { method: "DELETE" },
    ),

  sessionFileUrl: (sessionId: string, name: string) =>
    `${API_BASE}/sessions/${encodeURIComponent(sessionId)}/files/${encodeURIComponent(name)}`,

  getQueue: () => request<QueueStatus>("/queue"),

  updateQueueSettings: (input: QueueSettingsInput) =>
    request<QueueStatus>("/queue/settings", {
      method: "PUT",
      body: JSON.stringify(input),
    }),

  pauseQueue: () =>
    request<QueueStatus>("/queue/pause", { method: "POST" }),

  resumeQueue: () =>
    request<QueueStatus>("/queue/resume", { method: "POST" }),

  getRun: (id: string) => request<Run>(`/runs/${encodeURIComponent(id)}`),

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

  siteUrl: (runId: string) =>
    `${API_BASE}/runs/${encodeURIComponent(runId)}/site/`,
};
