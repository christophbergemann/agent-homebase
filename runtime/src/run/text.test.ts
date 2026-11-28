import { describe, expect, it } from "vitest";
import { finalAssistantText, messageText } from "./text.js";

describe("message text extraction", () => {
  it("joins text parts and ignores tool markers", () => {
    expect(
      messageText({
        parts: [
          { type: "text", text: "hello" },
          { type: "tool-call" },
          { type: "text", text: "world" },
        ],
      }),
    ).toBe("hello\nworld");
  });

  it("returns the last assistant message with text", () => {
    expect(
      finalAssistantText([
        { info: { role: "assistant" }, parts: [{ type: "text", text: "first" }] },
        { info: { role: "user" }, parts: [{ type: "text", text: "question" }] },
        { info: { role: "assistant" }, parts: [{ type: "text", text: "second" }] },
      ]),
    ).toBe("second");
  });

  it("returns an empty string when there is no assistant text", () => {
    expect(finalAssistantText([{ info: { role: "user" }, parts: [] }])).toBe("");
  });
});
