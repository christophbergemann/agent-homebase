import { fileExists, readIfExists } from "./output.js";

export const SESSION_STATE_VERSION = 1;

export interface RuntimeState {
  version: number;
  messages: unknown[];
  [key: string]: unknown;
}

export function statePath(): string | undefined {
  const value = process.env.HOMEBASE_STATE_PATH;
  return value && value.trim() ? value : undefined;
}

export function stateOutputPath(): string | undefined {
  const value = process.env.HOMEBASE_STATE_OUT;
  return value && value.trim() ? value : undefined;
}

export async function readStateFile(filePath: string): Promise<RuntimeState | null> {
  if (!(await fileExists(filePath))) return null;
  const raw = await readIfExists(filePath);
  if (raw === null || raw.trim().length === 0) return null;

  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    throw new Error("session state is not valid JSON");
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error("session state must be a JSON object");
  }
  const record = value as Record<string, unknown>;
  if (record.version !== SESSION_STATE_VERSION) {
    throw new Error(
      `unsupported session state version (expected ${SESSION_STATE_VERSION})`,
    );
  }
  if (!Array.isArray(record.messages)) {
    throw new Error("session state is missing a messages array");
  }
  return record as RuntimeState;
}
