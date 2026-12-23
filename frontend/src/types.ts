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

export interface ProviderModels {
  items: string[];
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
  userPrompt?: string | null;
  model: string;
  priority?: number;
  scheduledTaskId?: string | null;
  status: RunStatus;
  exitCode: number | null;
  error: string | null;
  createdAt: string;
  startedAt: string | null;
  finishedAt: string | null;
  sessionId?: string | null;
  turnIndex?: number | null;
  queuePosition?: number | null;
  enqueuedAt?: string | null;
  events?: RunEvent[];
  artifacts?: Artifact[];
}

export interface SessionSummary {
  id: string;
  title: string;
  turnCount: number;
  lastActivity: string | null;
  hasActiveTurn: boolean;
  latestTurnId: string | null;
  latestTurnStatus: RunStatus | null;
  queuedTurnId?: string | null;
  queuedTurnPosition?: number | null;
  skills: string[];
  taskId?: string | null;
  taskName?: string | null;
  origin?: string;
  createdAt: string;
  updatedAt: string;
}

export interface SessionDetail extends SessionSummary {
  turns: Run[];
}

export interface SessionList {
  items: SessionSummary[];
}

export interface SessionFile {
  name: string;
  sizeBytes: number;
  modifiedAt: string;
}

export interface SessionFiles {
  items: SessionFile[];
}

export interface CreateSessionInput {
  title?: string;
  skills?: string[];
  taskId?: string;
}

export interface Task {
  id: string;
  name: string;
  description: string;
  instructions: string;
  skills: string[];
  createdAt: string;
  updatedAt: string;
}

export interface TaskList {
  items: Task[];
}

export interface TaskInput {
  name: string;
  description?: string;
  instructions: string;
  skills: string[];
}

export type ScheduleKind = "interval" | "daily";
export type TelegramMode = "off" | "always" | "important";

export interface ScheduledTask {
  id: string;
  name: string;
  prompt: string;
  skills: string[];
  scheduleKind: ScheduleKind;
  intervalMinutes: number | null;
  atTime: string | null;
  enabled: boolean;
  telegramMode: TelegramMode;
  telegramFocus: string;
  sessionId: string | null;
  nextRunAt: string | null;
  lastRunAt: string | null;
  lastStatus: RunStatus | null;
  lastError: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ScheduledTaskList {
  items: ScheduledTask[];
}

export interface ScheduledTaskInput {
  name: string;
  prompt: string;
  skills: string[];
  scheduleKind: ScheduleKind;
  intervalMinutes?: number;
  atTime?: string;
  enabled: boolean;
  telegramMode: TelegramMode;
  telegramFocus: string;
}

export interface TelegramSettings {
  chatId: string;
  hasBotToken: boolean;
  botTokenHint: string | null;
  configured: boolean;
  updatedAt: string | null;
}

export interface TelegramUpdateInput {
  botToken?: string;
  chatId: string;
}

export interface TelegramTestResult {
  ok: boolean;
  error: string | null;
}

export interface SkillSecret {
  name: string;
  label: string;
  required: boolean;
  configured: boolean;
  enabled: boolean;
  hint: string | null;
}

export interface Skill {
  name: string;
  description: string;
  configured: boolean;
  useKey: boolean;
  secrets: SkillSecret[];
}

export interface SkillSecretsInput {
  secrets?: Record<string, string>;
  clear?: string[];
  useKey?: boolean;
}

export interface CreateTurnInput {
  prompt: string;
  model?: string;
}

export interface RunList {
  items: Run[];
  total: number;
}

export interface QueueEntry {
  position: number;
  run: Run;
  sessionId: string;
  enqueuedAt: string;
}

export interface QueueStatus {
  paused: boolean;
  maxParallelism: number;
  runningCount: number;
  slotsAvailable: number;
  queued: QueueEntry[];
  running: Run[];
}

export interface QueueSettingsInput {
  maxParallelism: number;
}

export interface ArtifactText {
  path: string;
  content: string;
}

export function findSiteEntry(artifacts?: Artifact[]): Artifact | undefined {
  return artifacts?.find(
    (artifact) => artifact.relativePath === "index.html" && !artifact.skipped,
  );
}
