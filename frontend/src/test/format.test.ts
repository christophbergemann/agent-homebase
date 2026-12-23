import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { formatBytes, formatRelative, formatTime } from "../format";

describe("formatRelative", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date("2026-11-29T12:00:00.000Z"));
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("rounds to a whole unit instead of showing fractions", () => {
    const value = formatRelative("2026-11-28T21:17:07.000Z");
    expect(value).toMatch(/15 hours ago/);
    expect(value).not.toMatch(/\d\.\d/);
  });

  it("reports recent times in minutes", () => {
    expect(formatRelative("2026-11-29T11:52:00.000Z")).toMatch(/8 minutes ago/);
  });

  it("formats future times", () => {
    expect(formatRelative("2026-11-29T14:00:00.000Z")).toMatch(/in 2 hours/);
  });

  it("returns a dash for missing or invalid values", () => {
    expect(formatRelative(null)).toBe("—");
    expect(formatRelative("not-a-date")).toBe("not-a-date");
  });
});

describe("formatBytes", () => {
  it("keeps small values in bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
  });

  it("scales to larger units", () => {
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(15 * 1024 * 1024)).toBe("15 MB");
  });
});

describe("formatTime", () => {
  it("returns a dash for missing values", () => {
    expect(formatTime(null)).toBe("—");
  });
});
