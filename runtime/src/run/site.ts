import path from "node:path";
import { fileExists, writeAtomic } from "./output.js";

export function escapeHtml(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function renderFallbackSite(message: string): string {
  const safe = escapeHtml(message.trim());
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Run result</title>
<style>
  :root { color-scheme: dark; }
  body { margin: 0; background: #020617; color: #e2e8f0; font: 16px/1.6 ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif; }
  main { max-width: 48rem; margin: 0 auto; padding: 2rem 1.25rem; }
  .note { margin: 0 0 1rem; color: #94a3b8; font-size: 0.85rem; }
  pre { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font: inherit; }
</style>
</head>
<body>
<main>
  <p class="note">The agent did not build a website; this is a text fallback.</p>
  <pre>${safe}</pre>
</main>
</body>
</html>
`;
}

export interface SiteFinalizeResult {
  siteExists: boolean;
  siteWritten: boolean;
  responseWritten: boolean;
}

/**
 * Ensure the output contract has a site entry. An agent-written index.html is
 * never overwritten; response.md remains an optional secondary artifact.
 */
export async function finalizeSite(
  dir: string,
  finalText: string,
): Promise<SiteFinalizeResult> {
  const trimmed = finalText.trim();
  const indexPath = path.join(dir, "index.html");
  const responsePath = path.join(dir, "response.md");

  let siteWritten = false;
  let responseWritten = false;

  if (!(await fileExists(indexPath)) && trimmed.length > 0) {
    await writeAtomic(indexPath, renderFallbackSite(trimmed));
    siteWritten = true;
  }

  if (!(await fileExists(responsePath)) && trimmed.length > 0) {
    await writeAtomic(responsePath, `${trimmed}\n`);
    responseWritten = true;
  }

  return {
    siteExists: await fileExists(indexPath),
    siteWritten,
    responseWritten,
  };
}
