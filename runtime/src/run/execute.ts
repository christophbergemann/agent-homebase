import "reflect-metadata";
import path from "node:path";
import type { INestApplicationContext, LogLevel } from "@nestjs/common";
import { NestFactory } from "@nestjs/core";
import { SessionService } from "@playspawn-games/agent-runtime-base";import { AppModule } from "../app.module.js";
import { readInput, type RunInput } from "./input.js";
import {
  HARNESS_VERSION,
  defaultOutputDir,
  ensureOutputDir,
  readIfExists,
  writeAtomic,
  writeResult,
  type RunOutcome,
} from "./output.js";
import { SYSTEM_PROMPT } from "./prompt.js";
import { finalAssistantText } from "./text.js";

let finished = false;
let resultWritten = false;
let activeDir = defaultOutputDir();
let activeRunId = "unknown";
let activeModel = "";

function now(): string {
  return new Date().toISOString();
}

function formatError(error: unknown): string {
  if (error instanceof Error) {
    return (error.stack ?? error.message).slice(0, 4_000);
  }
  return String(error).slice(0, 4_000);
}

function baseResult(
  runId: string,
  model: string,
  status: RunOutcome,
  startedAt: string,
  error?: string,
) {
  return {
    schemaVersion: 1 as const,
    runId,
    status,
    model,
    startedAt,
    finishedAt: now(),
    harnessVersion: HARNESS_VERSION,
    ...(error ? { error } : {}),
  };
}

async function finish(
  dir: string,
  result: ReturnType<typeof baseResult>,
): Promise<void> {
  if (resultWritten) return;
  resultWritten = true;
  await writeResult(dir, result);
}

function registerSignalHandlers(): void {
  const handler = () => {
    if (finished) return;
    finished = true;
    void finish(
      activeDir,
      baseResult(activeRunId, activeModel, "cancelled", now(), "cancelled by signal"),
    )
      .catch(() => undefined)
      .finally(() => process.exit(143));
  };
  process.once("SIGTERM", handler);
  process.once("SIGINT", handler);
}

export async function runOnce(): Promise<number> {
  registerSignalHandlers();

  const startedAt = now();
  const dir = defaultOutputDir();
  activeDir = dir;

  try {
    await ensureOutputDir(dir);
  } catch (error) {
    console.error(`cannot create output directory ${dir}: ${formatError(error)}`);
    return 1;
  }

  let input: RunInput;
  try {
    input = await readInput();
  } catch (error) {
    await finish(
      dir,
      baseResult("unknown", process.env.AGENT_MODEL ?? "", "failed", startedAt, formatError(error)),
    );
    finished = true;
    return 1;
  }

  activeRunId = input.runId;
  activeModel = input.model ?? process.env.AGENT_MODEL ?? "";

  let app: INestApplicationContext | undefined;

  try {
    app = await NestFactory.createApplicationContext(AppModule, {
      logger: ["error", "warn", "log"] as LogLevel[],
    });

    const sessions = app.get(SessionService);
    const session = sessions.create(`Homebase ${input.runId}`, "/workspace");
    const response = await sessions.sendMessage(session.id, input.prompt, {
      modelId: input.model,
      system: SYSTEM_PROMPT,
    });

    if (finished) return 143;

    const messages = sessions.messages(session.id);
    const text = finalAssistantText(messages) || finalAssistantText([response]);
    const responsePath = path.join(dir, "response.md");
    const existingResponse = await readIfExists(responsePath);
    if (existingResponse === null && text.trim().length > 0) {
      await writeAtomic(responsePath, `${text.trim()}\n`);
    }

    const state = sessions.exportState(session.id);
    if (state) {
      await writeAtomic(
        path.join(dir, "transcript.json"),
        JSON.stringify(state, null, 2) + "\n",
      );
    }

    const trace = sessions.exportTrace(session.id);
    if (trace) {
      await writeAtomic(
        path.join(dir, "trace.json"),
        JSON.stringify(trace, null, 2) + "\n",
      );
    }

    await finish(
      dir,
      baseResult(input.runId, activeModel, "succeeded", startedAt),
    );
    finished = true;
    await app.close().catch(() => undefined);
    return 0;
  } catch (error) {
    if (!finished) {
      await finish(
        dir,
        baseResult(input.runId, activeModel, "failed", startedAt, formatError(error)),
      );
      finished = true;
    }
    await app?.close().catch(() => undefined);
    return 1;
  }
}
