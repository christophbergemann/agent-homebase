import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import {
  useProvider,
  useProviderModels,
  useSaveProvider,
  useSaveSkillSecrets,
  useSkills,
  useSaveTelegram,
  useTelegramSettings,
  useTestProvider,
  useTestTelegram,
} from "../hooks";
import { ApiError } from "../api";
import { formatTime } from "../format";
import { Switch } from "../components/ui";
import type { Skill } from "../types";

const DEFAULT_BASE_URL = "https://api.trustedtokens.eu/v1";

export function SettingsPage() {
  const provider = useProvider();
  const providerModels = useProviderModels(Boolean(provider.data?.configured));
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
            className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
          />
          <span className="mt-1 block text-xs text-slate-500">
            OpenAI-compatible root. The backend appends{" "}
            <code className="text-slate-400">/chat/completions</code> after
            trimming a trailing slash.
          </span>
        </label>

        <div>
          <div className="mb-1.5 flex items-center justify-between gap-3">
            <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
              Default model
            </span>
            <button
              type="button"
              onClick={() => providerModels.refetch()}
              disabled={
                !provider.data?.configured || providerModels.isFetching
              }
              className="text-xs text-cyan-400 hover:underline disabled:opacity-40"
            >
              {providerModels.isFetching ? "Loading…" : "Refresh models"}
            </button>
          </div>
          {(providerModels.data?.items ?? []).length > 0 ? (
            <select
              aria-label="Default model"
              value={model}
              onChange={(event) => setModel(event.target.value)}
              className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none focus:border-cyan-500"
            >
              {!model && (
                <option value="" disabled>
                  Select a model
                </option>
              )}
              {model &&
                !(providerModels.data?.items ?? []).includes(model) && (
                  <option value={model}>{model} (current)</option>
                )}
              {providerModels.data?.items.map((entry) => (
                <option key={entry} value={entry}>
                  {entry}
                </option>
              ))}
            </select>
          ) : (
            <input
              aria-label="Default model"
              value={model}
              onChange={(event) => setModel(event.target.value)}
              spellCheck={false}
              placeholder="e.g. anthropic/claude-sonnet-4.5"
              className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
            />
          )}
          {providerModels.isError && provider.data?.configured && (
            <span className="mt-1 block text-xs text-amber-300">
              Could not load models from the provider; enter an id manually.
            </span>
          )}
        </div>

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
            className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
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

      <TelegramSettings />

      <SkillSettings />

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

function TelegramSettings() {
  const settings = useTelegramSettings();
  const save = useSaveTelegram();
  const test = useTestTelegram();
  const [botToken, setBotToken] = useState("");
  const [chatId, setChatId] = useState("");
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (settings.data) setChatId(settings.data.chatId);
  }, [settings.data]);

  const error =
    save.error instanceof ApiError
      ? save.error.message
      : save.error
        ? String(save.error)
        : null;

  async function submit(event: FormEvent) {
    event.preventDefault();
    setNotice(null);
    await save.mutateAsync({
      botToken: botToken.trim() || undefined,
      chatId: chatId.trim(),
    });
    setBotToken("");
    setNotice("Telegram settings saved.");
    test.reset();
  }

  async function onTest() {
    setNotice(null);
    try {
      const result = await test.mutateAsync();
      setNotice(
        result.ok
          ? "Test message sent."
          : `Test failed: ${result.error ?? "unknown error"}`,
      );
    } catch (error) {
      setNotice(
        `Test request failed: ${
          error instanceof ApiError ? error.message : String(error)
        }`,
      );
    }
  }

  return (
    <section className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/50 p-5">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold text-slate-200">Telegram</h2>
          <p className="mt-1 text-xs text-slate-500">
            Bot credentials for scheduled task notifications. The token is
            encrypted at rest and never returned to the browser.
          </p>
        </div>
        <span
          className={`rounded-full border px-2 py-0.5 text-[10px] ${
            settings.data?.configured
              ? "border-emerald-800 bg-emerald-950/50 text-emerald-300"
              : "border-amber-800 bg-amber-950/40 text-amber-300"
          }`}
        >
          {settings.data?.configured ? "Configured" : "Not configured"}
        </span>
      </div>

      <form onSubmit={submit} className="space-y-3">
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Bot token
          </span>
          <input
            type="password"
            value={botToken}
            onChange={(event) => setBotToken(event.target.value)}
            autoComplete="new-password"
            placeholder={
              settings.data?.hasBotToken
                ? `Stored (${settings.data.botTokenHint ?? "configured"}). Leave blank to keep.`
                : "Paste the Telegram bot token"
            }
            className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
          />
        </label>

        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Chat id
          </span>
          <input
            value={chatId}
            onChange={(event) => setChatId(event.target.value)}
            placeholder="e.g. 123456789 or @channel"
            className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
          />
        </label>

        {error && (
          <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
            {error}
          </p>
        )}
        {notice && <p className="text-xs text-emerald-300">{notice}</p>}

        <div className="flex flex-wrap items-center gap-3">
          <button
            type="submit"
            disabled={save.isPending || !chatId.trim()}
            className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:opacity-40"
          >
            {save.isPending ? "Saving…" : "Save Telegram settings"}
          </button>
          <button
            type="button"
            onClick={onTest}
            disabled={test.isPending || !settings.data?.configured}
            className="rounded-lg border border-slate-700 px-3 py-2 text-sm text-slate-300 hover:border-cyan-700 hover:text-cyan-200 disabled:opacity-40"
          >
            {test.isPending ? "Sending…" : "Send test message"}
          </button>
        </div>
      </form>
    </section>
  );
}

function SkillSettings() {
  const skills = useSkills();

  return (
    <section className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/50 p-5">
      <div>
        <h2 className="text-sm font-semibold text-slate-200">Skills</h2>
        <p className="mt-1 text-xs text-slate-500">
          Credentials for opt-in skills. Keys are encrypted at rest and are only
          returned to the turn container that selected the skill.
        </p>
      </div>

      {skills.isLoading && (
        <p className="text-sm text-slate-500">Loading skills…</p>
      )}
      {skills.isError && (
        <p className="text-sm text-rose-300">
          Could not load skills: {String(skills.error)}
        </p>
      )}
      {skills.data && skills.data.length === 0 && (
        <p className="text-sm text-slate-500">No skills are installed.</p>
      )}
      {skills.data?.map((skill) => (
        <SkillSecretForm key={skill.name} skill={skill} />
      ))}
    </section>
  );
}

function SkillSecretForm({ skill }: { skill: Skill }) {
  const save = useSaveSkillSecrets(skill.name);
  const [values, setValues] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState<string | null>(null);

  const optionalOnly = skill.secrets.every((secret) => !secret.required);
  const anyStored = skill.secrets.some((secret) => secret.configured);
  const hasOptionalSecret = skill.secrets.some((secret) => !secret.required);
  const showKeyToggle = anyStored && hasOptionalSecret;
  const requiredKeyDisabled =
    anyStored && !skill.useKey && !hasOptionalSecret;
  const status = skill.useKey
    ? "Key in use"
    : skill.configured
      ? optionalOnly
        ? "Keyless"
        : "Ready"
      : "Key needed";

  const error =
    save.error instanceof ApiError
      ? save.error.message
      : save.error
        ? String(save.error)
        : null;

  async function submit(event: FormEvent) {
    event.preventDefault();
    setNotice(null);
    const secrets = Object.fromEntries(
      Object.entries(values).filter(([, value]) => value.trim().length > 0),
    );
    await save.mutateAsync({ secrets });
    setValues({});
    setNotice(`${skill.name} credentials saved.`);
  }

  async function toggleKey() {
    setNotice(null);
    await save.mutateAsync({ useKey: !skill.useKey });
    setNotice(
      skill.useKey
        ? "Stored key disabled. Keyless mode is active."
        : "Stored key enabled.",
    );
  }

  return (
    <form
      onSubmit={submit}
      className="space-y-3 rounded-lg border border-slate-800 bg-slate-950/40 p-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-medium text-slate-200">{skill.name}</h3>
          <p className="mt-0.5 text-xs text-slate-500">{skill.description}</p>
        </div>
        <span
          className={`rounded-full border px-2 py-0.5 text-[10px] ${
            skill.useKey || skill.configured
              ? "border-emerald-800 bg-emerald-950/50 text-emerald-300"
              : "border-amber-800 bg-amber-950/40 text-amber-300"
          }`}
        >
          {status}
        </span>
      </div>

      {optionalOnly && !anyStored && (
        <p className="text-xs text-slate-500">
          No key is required. Keyless requests are rate-limited.
        </p>
      )}
      {anyStored && !skill.useKey && hasOptionalSecret && (
        <p className="text-xs text-amber-300">
          The stored key is kept but not sent. Keyless mode is active.
        </p>
      )}
      {requiredKeyDisabled && (
        <p className="text-xs text-amber-300">
          The stored key is disabled. Save the key again to enable this skill.
        </p>
      )}

      {skill.secrets.length === 0 ? (
        <p className="text-xs text-slate-500">
          This skill needs no credentials.
        </p>
      ) : (
        skill.secrets.map((secret) => (
          <label key={secret.name} className="block">
            <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
              {secret.label}
            </span>
            <input
              type="password"
              value={values[secret.name] ?? ""}
              onChange={(event) =>
                setValues((current) => ({
                  ...current,
                  [secret.name]: event.target.value,
                }))
              }
              autoComplete="new-password"
              placeholder={
                secret.configured
                  ? `Stored (${secret.hint ?? "configured"}). Leave blank to keep.`
                  : secret.required
                    ? `Paste ${secret.label}`
                    : `Optional — paste ${secret.label} for higher limits`
              }
              className="w-full rounded-lg border border-line bg-field px-3 py-2 font-mono text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
            />
          </label>
        ))
      )}

      {error && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {error}
        </p>
      )}
      {notice && (
        <p className="text-xs text-emerald-300">{notice}</p>
      )}

      {showKeyToggle && (
        <div className="flex items-center gap-2 text-sm text-slate-300">
          <Switch
            aria-label="Use stored key"
            checked={skill.useKey}
            onCheckedChange={() => toggleKey()}
            disabled={save.isPending}
          />
          Use stored key
        </div>
      )}

      {skill.secrets.length > 0 && (
        <div className="flex flex-wrap items-center gap-3">
          <button
            type="submit"
            disabled={save.isPending}
            className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-200 transition-colors hover:border-cyan-700 hover:text-cyan-300 disabled:opacity-40"
          >
            {save.isPending ? "Saving…" : `Save ${skill.name} credential`}
          </button>
        </div>
      )}
    </form>
  );
}
