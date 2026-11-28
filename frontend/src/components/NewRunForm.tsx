import { useState } from "react";
import type { FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useCreateRun, useProvider } from "../hooks";
import { ApiError } from "../api";

export function NewRunForm() {
  const navigate = useNavigate();
  const provider = useProvider();
  const createRun = useCreateRun();
  const [prompt, setPrompt] = useState("");
  const [model, setModel] = useState("");

  const configured = provider.data?.configured ?? false;
  const error =
    createRun.error instanceof ApiError
      ? createRun.error.message
      : createRun.error
        ? String(createRun.error)
        : null;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!prompt.trim()) return;
    const run = await createRun.mutateAsync({
      prompt: prompt.trim(),
      model: model.trim() || undefined,
    });
    setPrompt("");
    setModel("");
    navigate(`/runs/${run.id}`);
  }

  return (
    <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold text-slate-200">New run</h2>
          <p className="mt-1 text-xs text-slate-500">
            The agent runs in an isolated container and writes its response to a
            captured output directory.
          </p>
        </div>
      </div>

      {!configured && !provider.isLoading && (
        <div className="mt-4 rounded-lg border border-amber-800 bg-amber-950/40 px-4 py-3 text-sm text-amber-200">
          Configure a provider before creating a run.{" "}
          <Link to="/settings" className="font-medium underline">
            Open settings
          </Link>
        </div>
      )}

      <form className="mt-4 space-y-3" onSubmit={submit}>
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Prompt
          </span>
          <textarea
            value={prompt}
            onChange={(event) => setPrompt(event.target.value)}
            rows={5}
            placeholder="Describe what the agent should do. Its answer will be captured from output/response.md."
            className="w-full resize-y rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-600 focus:border-cyan-600"
          />
        </label>
        <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
          <label className="block flex-1">
            <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
              Model override (optional)
            </span>
            <input
              value={model}
              onChange={(event) => setModel(event.target.value)}
              placeholder={provider.data?.model ?? "provider default"}
              className="w-full rounded-lg border border-slate-700 bg-slate-950/70 px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-600 focus:border-cyan-600"
            />
          </label>
          <button
            type="submit"
            disabled={!configured || !prompt.trim() || createRun.isPending}
            className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:cursor-not-allowed disabled:opacity-40"
          >
            {createRun.isPending ? "Starting…" : "Start run"}
          </button>
        </div>
      </form>

      {error && (
        <p className="mt-3 rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {error}
        </p>
      )}
    </section>
  );
}
