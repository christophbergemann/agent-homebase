import { mkdtemp, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { readStateFile, SESSION_STATE_VERSION } from "./state.js";

async function stateFile(contents: string): Promise<string> {
  const dir = await mkdtemp(path.join(tmpdir(), "homebase-state-"));
  const file = path.join(dir, "state.json");
  await writeFile(file, contents, "utf8");
  return file;
}

describe("readStateFile", () => {
  it("reads a supported state file", async () => {
    const file = await stateFile(
      JSON.stringify({
        version: SESSION_STATE_VERSION,
        messages: [{ role: "user", content: "hello" }],
      }),
    );
    await expect(readStateFile(file)).resolves.toMatchObject({
      version: SESSION_STATE_VERSION,
      messages: [{ role: "user", content: "hello" }],
    });
  });

  it("returns null for a missing file", async () => {
    await expect(
      readStateFile(path.join(tmpdir(), "missing-homebase-state")),
    ).resolves.toBeNull();
  });

  it("returns null for an empty file", async () => {
    const file = await stateFile("   ");
    await expect(readStateFile(file)).resolves.toBeNull();
  });

  it("rejects malformed JSON", async () => {
    const file = await stateFile("{not json");
    await expect(readStateFile(file)).rejects.toThrow(/valid JSON/);
  });

  it("rejects an unsupported version", async () => {
    const file = await stateFile(
      JSON.stringify({ version: 99, messages: [] }),
    );
    await expect(readStateFile(file)).rejects.toThrow(/unsupported/);
  });

  it("rejects missing messages", async () => {
    const file = await stateFile(
      JSON.stringify({ version: SESSION_STATE_VERSION }),
    );
    await expect(readStateFile(file)).rejects.toThrow(/messages/);
  });
});
