import { readFile } from "node:fs/promises";

export interface RunInput {
  runId: string;
  prompt: string;
  model?: string;
}

export function defaultInputPath(): string {
  return process.env.HOMEBASE_INPUT_PATH ?? "/workspace/.homebase/input.json";
}

export async function readInput(filePath = defaultInputPath()): Promise<RunInput> {
  let raw: string;
  try {
    raw = await readFile(filePath, "utf8");
  } catch (error) {
    throw new Error(
      `cannot read input file at ${filePath}: ${error instanceof Error ? error.message : String(error)}`,
    );
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    throw new Error(`input file at ${filePath} is not valid JSON`);
  }

  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error("input must be a JSON object");
  }

  const record = parsed as Record<string, unknown>;
  const prompt = typeof record.prompt === "string" ? record.prompt.trim() : "";
  if (!prompt) {
    throw new Error("input.prompt must be a non-empty string");
  }

  const runId =
    typeof record.runId === "string" && record.runId.trim().length > 0
      ? record.runId.trim()
      : "unknown";
  const model =
    typeof record.model === "string" && record.model.trim().length > 0
      ? record.model.trim()
      : undefined;

  return { runId, prompt, model };
}
