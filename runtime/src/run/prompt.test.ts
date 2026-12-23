import { describe, expect, it } from "vitest";
import { SYSTEM_PROMPT, systemPrompt } from "./prompt.js";

describe("system prompt", () => {
  it("describes optional skills and secret handling", () => {
    expect(SYSTEM_PROMPT).toContain("<available_skills>");
    expect(SYSTEM_PROMPT).toContain("skill tool");
    expect(SYSTEM_PROMPT).toContain("Never print");
    expect(SYSTEM_PROMPT).toContain("index.html");
    expect(SYSTEM_PROMPT).toContain("read-only root filesystem");
  });

  it("points the agent at session attachments", () => {
    expect(SYSTEM_PROMPT).toContain("/workspace/files");
    expect(SYSTEM_PROMPT).toContain("read-only");
  });

  it("tells follow-up turns to update the seeded site in place", () => {
    expect(SYSTEM_PROMPT).toContain("already");
    expect(SYSTEM_PROMPT).toContain("contains the current site from the previous turn");
    expect(SYSTEM_PROMPT).toContain("update those files in place");
  });

  it("uses the actual per-turn output directory", () => {
    const prompt = systemPrompt("/workspace/.homebase/turns/run-1/output");
    expect(prompt).toContain(
      "build a self-contained static website in\n/workspace/.homebase/turns/run-1/output",
    );
    expect(prompt).toContain(
      "write a plain-text response to /workspace/.homebase/turns/run-1/output/response.md",
    );
  });
});
