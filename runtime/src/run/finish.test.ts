import { describe, expect, it } from "vitest";
import { finishError } from "./finish.js";

describe("finishError", () => {
  it("accepts a normal stop", () => {
    expect(finishError("stop")).toBeNull();
    expect(finishError(undefined)).toBeNull();
  });

  it("explains the step limit", () => {
    expect(finishError("max_steps")).toContain("step limit");
    expect(finishError("max_steps")).toContain("HOMEBASE_AGENT_MAX_STEPS");
  });

  it("reports other incomplete finishes", () => {
    expect(finishError("attempt_timeout")).toContain("time budget");
    expect(finishError("weird_reason")).toContain("weird_reason");
  });
});
