import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { readInput } from "./input.js";

async function tempInput(contents: string): Promise<string> {
  const dir = await mkdtemp(path.join(tmpdir(), "homebase-input-"));
  const file = path.join(dir, "input.json");
  await writeFile(file, contents, "utf8");
  return file;
}

describe("readInput", () => {
  it("reads a valid input file", async () => {
    const file = await tempInput(
      JSON.stringify({ runId: "run-1", prompt: "  hello  ", model: " test-model " }),
    );
    await expect(readInput(file)).resolves.toEqual({
      runId: "run-1",
      prompt: "hello",
      model: "test-model",
    });
  });

  it("rejects an empty prompt", async () => {
    const file = await tempInput(JSON.stringify({ prompt: "   " }));
    await expect(readInput(file)).rejects.toThrow(/non-empty/);
  });

  it("rejects malformed JSON", async () => {
    const file = await tempInput("{not json");
    await expect(readInput(file)).rejects.toThrow(/valid JSON/);
  });

  it("defaults an unknown run id", async () => {
    const file = await tempInput(JSON.stringify({ prompt: "hello" }));
    await expect(readInput(file)).resolves.toMatchObject({
      runId: "unknown",
      prompt: "hello",
    });
  });

  it("reads session turn metadata", async () => {
    const file = await tempInput(
      JSON.stringify({
        runId: "turn-2",
        prompt: "continue",
        sessionId: "session-1",
        turnIndex: 2,
      }),
    );
    await expect(readInput(file)).resolves.toMatchObject({
      sessionId: "session-1",
      turnIndex: 2,
    });
  });
});
