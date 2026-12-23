import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { access, constants } from "node:fs/promises";
import path from "node:path";

export type RunOutcome = "succeeded" | "failed" | "cancelled";

export interface RunResult {
  schemaVersion: 1;
  runId: string;
  status: RunOutcome;
  model: string;
  startedAt: string;
  finishedAt: string;
  harnessVersion: string;
  error?: string;
}

export const HARNESS_VERSION = "0.1.0";

export function defaultOutputDir(): string {
  return process.env.HOMEBASE_OUTPUT_DIR ?? "/workspace/output";
}

export async function ensureOutputDir(dir = defaultOutputDir()): Promise<string> {
  await mkdir(dir, { recursive: true });
  return dir;
}

export async function readIfExists(filePath: string): Promise<string | null> {
  try {
    return await readFile(filePath, "utf8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw error;
  }
}

export async function fileExists(filePath: string): Promise<boolean> {
  try {
    await access(filePath, constants.F_OK);
    return true;
  } catch {
    return false;
  }
}

export async function writeAtomic(filePath: string, contents: string): Promise<void> {
  await mkdir(path.dirname(filePath), { recursive: true });
  const temporary = `${filePath}.tmp-${process.pid}`;
  try {
    await writeFile(temporary, contents, "utf8");
    await rename(temporary, filePath);
  } catch (error) {
    await rm(temporary, { force: true }).catch(() => undefined);
    throw error;
  }
}

export async function writeResult(
  dir: string,
  result: RunResult,
): Promise<void> {
  await writeAtomic(
    path.join(dir, "result.json"),
    JSON.stringify(result, null, 2) + "\n",
  );
}
