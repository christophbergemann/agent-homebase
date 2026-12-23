import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import { Link } from "react-router-dom";
import { ApiError } from "../api";
import {
  useCancelRun,
  usePauseQueue,
  useQueue,
  useQueueSettings,
  useResumeQueue,
} from "../hooks";
import { StatusBadge } from "../components/StatusBadge";
import { formatRelative, formatTime } from "../format";
import type { QueueEntry, QueueStatus } from "../types";

export function QueuePage() {
  const queue = useQueue();
  const settings = useQueueSettings();
  const pause = usePauseQueue();
  const resume = useResumeQueue();
  const [maxParallelism, setMaxParallelism] = useState("2");

  useEffect(() => {
    if (queue.data) setMaxParallelism(String(queue.data.maxParallelism));
  }, [queue.data?.maxParallelism]);

  const actionError =
    settings.error instanceof ApiError
      ? settings.error.message
      : settings.error
        ? String(settings.error)
        : pause.error instanceof ApiError
          ? pause.error.message
          : pause.error
            ? String(pause.error)
            : resume.error instanceof ApiError
              ? resume.error.message
              : resume.error
                ? String(resume.error)
                : null;

  function saveSettings(event: FormEvent) {
    event.preventDefault();
    const value = Number(maxParallelism);
    if (!Number.isInteger(value) || value < 1) return;
    settings.mutate({ maxParallelism: value });
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            Queue
          </h1>
          <p className="mt-1 text-sm text-slate-400">
            Session turns waiting for a container slot, in the order they will
            start.
          </p>
        </div>
        {queue.data && (
          <span
            className={`inline-flex items-center gap-2 rounded-full border px-2.5 py-1 text-xs ${
              queue.data.paused
                ? "border-amber-800 bg-amber-950/60 text-amber-300"
                : "border-emerald-800 bg-emerald-950/60 text-emerald-300"
            }`}
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                queue.data.paused ? "bg-amber-400" : "bg-emerald-400"
              }`}
            />
            {queue.data.paused ? "Paused" : "Running"}
          </span>
        )}
      </div>

      {queue.isLoading && (
        <p className="text-sm text-slate-500">Loading queue…</p>
      )}
      {queue.isError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          Could not load the queue:{" "}
          {queue.error instanceof ApiError
            ? queue.error.message
            : String(queue.error)}
        </p>
      )}
      {actionError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {actionError}
        </p>
      )}

      {queue.data && (
        <>
          <section className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <Stat label="Running" value={queue.data.runningCount} />
            <Stat label="Waiting" value={queue.data.queued.length} />
            <Stat label="Slots available" value={queue.data.slotsAvailable} />
            <Stat label="Max parallelism" value={queue.data.maxParallelism} />
          </section>

          <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
            <div className="flex flex-wrap items-end justify-between gap-4">
              <div>
                <h2 className="text-sm font-semibold text-slate-200">
                  Scheduler controls
                </h2>
                <p className="mt-1 text-xs text-slate-500">
                  Pausing stops new starts. Running turns continue to completion.
                </p>
              </div>
              <button
                type="button"
                onClick={() => {
                  if (queue.data?.paused) {
                    resume.mutate();
                  } else {
                    pause.mutate();
                  }
                }}
                disabled={pause.isPending || resume.isPending}
                className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-200 hover:border-cyan-700 hover:text-cyan-300 disabled:opacity-40"
              >
                {queue.data.paused ? "Resume queue" : "Pause queue"}
              </button>
            </div>

            <form
              onSubmit={saveSettings}
              className="mt-4 flex flex-wrap items-end gap-3"
            >
              <label className="block">
                <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                  Max parallelism
                </span>
                <input
                  type="number"
                  min={1}
                  value={maxParallelism}
                  onChange={(event) => setMaxParallelism(event.target.value)}
                  className="w-28 rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                />
              </label>
              <button
                type="submit"
                disabled={
                  settings.isPending ||
                  !maxParallelism ||
                  Number(maxParallelism) < 1
                }
                className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:cursor-not-allowed disabled:opacity-40"
              >
                {settings.isPending ? "Saving…" : "Save"}
              </button>
            </form>
          </section>

          <QueueList queue={queue.data} />

          <section className="rounded-xl border border-slate-800 bg-slate-900/50">
            <div className="flex items-center justify-between border-b border-slate-800 px-4 py-2">
              <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
                Running now
              </h2>
              <span className="text-xs text-slate-500">
                {queue.data.running.length} active
              </span>
            </div>
            {queue.data.running.length === 0 ? (
              <p className="px-4 py-8 text-center text-sm text-slate-500">
                No turns are executing.
              </p>
            ) : (
              <ul className="divide-y divide-slate-800">
                {queue.data.running.map((run) => (
                  <li
                    key={run.id}
                    className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:gap-4"
                  >
                    <div className="flex w-28 shrink-0 items-center">
                      <StatusBadge status={run.status} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <Link
                        to={`/runs/${run.id}`}
                        className="block truncate text-sm text-slate-200 hover:text-cyan-300"
                      >
                        {run.userPrompt ?? run.prompt}
                      </Link>
                      <p className="mt-0.5 text-xs text-slate-500">
                        {run.sessionId ? (
                          <Link
                            to={`/sessions/${run.sessionId}`}
                            className="text-cyan-400 hover:underline"
                          >
                            Session {run.sessionId.slice(0, 8)}
                          </Link>
                        ) : (
                          "Session unavailable"
                        )}
                        {run.turnIndex != null ? ` · turn #${run.turnIndex}` : ""}
                        {run.startedAt
                          ? ` · started ${formatRelative(run.startedAt)}`
                          : ""}
                      </p>
                    </div>
                    <span className="font-mono text-[11px] text-slate-500">
                      {run.id.slice(0, 8)}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}
    </div>
  );
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900/50 px-4 py-3">
      <p className="text-xs uppercase tracking-wide text-slate-500">{label}</p>
      <p className="mt-1 text-2xl font-semibold text-slate-100">{value}</p>
    </div>
  );
}

function QueueList({ queue }: { queue: QueueStatus }) {
  return (
    <section className="rounded-xl border border-slate-800 bg-slate-900/50">
      <div className="flex items-center justify-between border-b border-slate-800 px-4 py-2">
        <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
          Waiting
        </h2>
        <span className="text-xs text-slate-500">
          {queue.queued.length} queued
        </span>
      </div>
      {queue.queued.length === 0 ? (
        <p className="px-4 py-8 text-center text-sm text-slate-500">
          Nothing is waiting. Add a turn from a session to queue work.
        </p>
      ) : (
        <ul className="divide-y divide-slate-800">
          {queue.queued.map((entry) => (
            <QueuedRow key={entry.run.id} entry={entry} />
          ))}
        </ul>
      )}
    </section>
  );
}

function QueuedRow({ entry }: { entry: QueueEntry }) {
  const cancel = useCancelRun(entry.run.id);
  const error = cancel.error instanceof ApiError ? cancel.error.message : null;

  return (
    <li className="flex flex-col gap-2 px-4 py-3 sm:flex-row sm:items-center sm:gap-4">
      <span className="grid h-7 w-7 shrink-0 place-items-center rounded-full bg-slate-800 text-xs font-semibold text-slate-300">
        {entry.position}
      </span>
      <div className="min-w-0 flex-1">
        <Link
          to={`/runs/${entry.run.id}`}
          className="block truncate text-sm text-slate-200 hover:text-cyan-300"
        >
          {entry.run.userPrompt ?? entry.run.prompt}
        </Link>
        <p className="mt-0.5 text-xs text-slate-500">
          <Link
            to={`/sessions/${entry.sessionId}`}
            className="text-cyan-400 hover:underline"
          >
            Session {entry.sessionId.slice(0, 8)}
          </Link>
          {entry.run.turnIndex != null ? ` · turn #${entry.run.turnIndex}` : ""} ·{" "}
          queued {formatRelative(entry.enqueuedAt)} ({formatTime(entry.enqueuedAt)}
          )
        </p>
        {error && <p className="mt-1 text-xs text-rose-300">{error}</p>}
      </div>
      <button
        type="button"
        onClick={() => cancel.mutate()}
        disabled={cancel.isPending}
        className="rounded-lg border border-slate-700 px-3 py-1 text-xs font-medium text-slate-300 hover:border-rose-700 hover:text-rose-300 disabled:opacity-40"
      >
        {cancel.isPending ? "Cancelling…" : "Cancel"}
      </button>
    </li>
  );
}
