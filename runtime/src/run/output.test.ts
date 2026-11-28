import { mkdtemp, readFile, readdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  HARNESS_VERSION,
  readIfExists,
  writeAtomic,
  writeResult,
} from "./output.js";

describe("output helpers", () => {
  it("writes atomically without leaving temporary files", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-output-"));
    const file = path.join(dir, "response.md");
    await writeAtomic(file, "# hello\n");
    await expect(readFile(file, "utf8")).resolves.toBe("# hello\n");
    const entries = await readdir(dir);
    expect(entries).toEqual(["response.md"]);
  });

  it("returns null for a missing file", async () => {
    await expect(readIfExists(path.join(tmpdir(), "missing-homebase-file"))).resolves.toBeNull();
  });

  it("writes a result document", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-result-"));
    await writeResult(dir, {
      schemaVersion: 1,
      runId: "run-1",
      status: "succeeded",
      model: "m",
      startedAt: new Date().toISOString(),
      finishedAt: new Date().toISOString(),
      harnessVersion: HARNESS_VERSION,
    });
    const parsed = JSON.parse(
      await readFile(path.join(dir, "result.json"), "utf8"),
    ) as { status: string; harnessVersion: string };
    expect(parsed.status).toBe("succeeded");
    expect(parsed.harnessVersion).toBe(HARNESS_VERSION);
  });
});
