import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  escapeHtml,
  finalizeSite,
  renderFallbackSite,
} from "./site.js";

describe("site fallback", () => {
  it("escapes HTML metacharacters", () => {
    expect(escapeHtml(`<script>"x" & 'y'</script>`)).toBe(
      "&lt;script&gt;&quot;x&quot; &amp; &#39;y&#39;&lt;/script&gt;",
    );
  });

  it("renders a self-contained fallback page", () => {
    const html = renderFallbackSite("<b>hello</b>");
    expect(html).toContain("<!doctype html>");
    expect(html).toContain("&lt;b&gt;hello&lt;/b&gt;");
    expect(html).not.toContain("<b>hello</b>");
  });

  it("writes index.html and response.md when the agent wrote neither", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-site-"));
    const result = await finalizeSite(dir, "Hello from the agent");

    expect(result).toEqual({
      siteExists: true,
      siteWritten: true,
      responseWritten: true,
    });
    expect(await readFile(path.join(dir, "index.html"), "utf8")).toContain(
      "Hello from the agent",
    );
    expect(await readFile(path.join(dir, "response.md"), "utf8")).toBe(
      "Hello from the agent\n",
    );
  });

  it("preserves an agent-authored site", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-site-"));
    await writeFile(path.join(dir, "index.html"), "<h1>agent site</h1>", "utf8");

    const result = await finalizeSite(dir, "chat text");

    expect(result.siteWritten).toBe(false);
    expect(await readFile(path.join(dir, "index.html"), "utf8")).toBe(
      "<h1>agent site</h1>",
    );
    expect(result.siteExists).toBe(true);
  });

  it("preserves an agent-authored response.md", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-site-"));
    await writeFile(path.join(dir, "response.md"), "agent text\n", "utf8");

    const result = await finalizeSite(dir, "chat text");

    expect(result.responseWritten).toBe(false);
    expect(await readFile(path.join(dir, "response.md"), "utf8")).toBe(
      "agent text\n",
    );
  });

  it("reports a missing site when there is no site and no text", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-site-"));

    const result = await finalizeSite(dir, "   ");

    expect(result.siteExists).toBe(false);
    expect(result.siteWritten).toBe(false);
    expect(result.responseWritten).toBe(false);
  });

  it("keeps an agent site when there is no final text", async () => {
    const dir = await mkdtemp(path.join(tmpdir(), "homebase-site-"));
    await writeFile(path.join(dir, "index.html"), "<h1>site</h1>", "utf8");

    const result = await finalizeSite(dir, "");

    expect(result.siteExists).toBe(true);
    expect(result.siteWritten).toBe(false);
    expect(result.responseWritten).toBe(false);
  });
});
