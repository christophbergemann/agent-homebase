import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { useProvider, useSaveProvider, useTestProvider } from "../hooks";
import { ApiError } from "../api";
import { formatTime } from "../format";

const DEFAULT_BASE_URL = "https://api.trustedtokens.eu/v1";

export function SettingsPage() {
  const provider = useProvider();
  const saveProvider = useSaveProvider();
  const testProvider = useTestProvider();

  const [baseUrl, setBaseUrl] = useState(DEFAULT_BASE_URL);
  const [model, setModel] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (provider.data) {
      setBaseUrl(provider.data.baseUrl ?? DEFAULT_BASE_URL);
      setModel(provider.data.model ?? "");
    }
  }, [provider.data]);

  const saveError =
    saveProvider.error instanceof ApiError
      ? saveProvider.error.message
      : saveProvider.error
        ? String(saveProvider.error)
        : null;

  function validate(): string | null {
    try {
      const url = new URL(baseUrl);
      if (!["http:", "https:"].includes(url.protocol)) {
        return "Base URL must use http or https.";
      }
    } catch {
      return "Base URL must be an absolute URL.";
    }
    if (!model.trim()) return "Model is required.";
    if (!provider.data?.hasApiKey && !apiKey.trim()) {
      return "An API key is required the first time.";
    }
    return null;
  }

  async function onSubmit(event: FormEvent) {
    event.preventDefault();
    setNotice(null);
    const problem = validate();
    if (problem) {
      setNotice(problem);
      return;
    }
    await saveProvider.mutateAsync({
      baseUrl: baseUrl.trim(),
      model: model.trim(),
      apiKey: apiKey.trim() || undefined,
    });
    setApiKey("");
    setNotice("Provider settings saved.");
    testProvider.reset();
  }

  async function onTest() {
    setNotice(null);
    try {
      const result = await testProvider.mutateAsync();
      setNotice(
        result.ok
          ? `Connection succeeded in ${result.latencyMs} ms.`
          : `Connection failed: ${result.error ?? "unknown error"}`,
      );
    } catch (error) {
      setNotice(
        error instanceof ApiError ? error.message : `Connection failed: ${error}`,
      );
    }
  }

  return (
    <div className="mx-auto max-w-2xl space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight text-white">
          Provider settings
        </h1>
        <p className="mt-1 text-sm text-slate-400">
          The backend injects these values into each run container. The API key
          is encrypted at rest and is never returned by the API.
        </p>
      </div>

      <form
        onSubmit={onSubmit}
        className="space-y-5 rounded-xl border border-slate-800 bg-slate-900/50 p-5"
      >
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Base URL
          </span>
          <input
            value={baseUrl}
            onChange={(event) => setBaseUrl(event.target.value)}
            spellCheck={false}
            placeholder={DEFAULT_BASE_URL}
            className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-600 focus:border-cyan-600"
          />
          <span className="mt-1 block text-xs text-slate-500">
            OpenAI-compatible root. The backend appends{" "}
            <code className="text-slate-400">/chat/completions</code> after
            trimming a trailing slash.
          </span>
        </label>

        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Default model
          </span>
          <input
            value={model}
            onChange={(event) => setModel(event.target.value)}
            spellCheck={false}
            placeholder="e.g. anthropic/claude-sonnet-4.5"
            className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-600 focus:border-cyan-600"
          />
        </label>

        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            API key
          </span>
          <input
            type="password"
            value={apiKey}
            onChange={(event) => setApiKey(event.target.value)}
            autoComplete="new-password"
            placeholder={
              provider.data?.hasApiKey
                ? `Stored (${provider.data.apiKeyHint ?? "configured"}). Leave blank to keep.`
                : "Paste the TrustedTokens API key"
            }
            className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-600 focus:border-cyan-600"
          />
        </label>

        {saveError && (
          <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
            {saveError}
          </p>
        )}
        {notice && (
          <p className="rounded-lg border border-slate-700 bg-slate-950/60 px-3 py-2 text-sm text-slate-300">
            {notice}
          </p>
        )}

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="submit"
            disabled={saveProvider.isPending}
            className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:opacity-40"
          >
            {saveProvider.isPending ? "Saving…" : "Save settings"}
          </button>
          <button
            type="button"
            onClick={onTest}
            disabled={testProvider.isPending || !provider.data?.configured}
            className="rounded-lg border border-slate-700 px-4 py-2 text-sm font-medium text-slate-200 transition-colors hover:border-slate-500 disabled:opacity-40"
          >
            {testProvider.isPending ? "Testing…" : "Test saved connection"}
          </button>
          {provider.data?.updatedAt && (
            <span className="text-xs text-slate-500">
              Updated {formatTime(provider.data.updatedAt)}
            </span>
          )}
        </div>
      </form>

      <div className="rounded-xl border border-slate-800 bg-slate-900/30 p-5 text-sm text-slate-400">
        <h2 className="text-sm font-semibold text-slate-200">
          About the stored key
        </h2>
        <p className="mt-2">
          The API key is encrypted with AES-256-GCM using a key from{" "}
          <code className="text-slate-300">HOMEBASE_SECRET_KEY</code> or{" "}
          <code className="text-slate-300">data/secret.key</code>. It is written
          to the container environment at creation time and is never placed in
          labels, command lines, or logs. You can rotate it at any time by
          saving a new value.
        </p>
        <p className="mt-2">
          Missing a token for the private runtime package? See{" "}
          <code className="text-slate-300">docs/setup.md</code> in the
          repository for the token and image-build steps.
        </p>
      </div>
    </div>
  );
}
