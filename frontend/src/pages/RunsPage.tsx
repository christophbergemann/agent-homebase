import { useState } from "react";
import { Link } from "react-router-dom";
import { useRuns } from "../hooks";
import { isActiveStatus, type RunStatus } from "../types";
import { StatusBadge } from "../components/StatusBadge";
import { ToggleGroup, ToggleGroupItem } from "../components/ui";
import { formatRelative, formatTime } from "../format";

const FILTERS: Array<{ label: string; value: RunStatus | undefined }> = [
  { label: "All", value: undefined },
  { label: "Queued", value: "queued" },
  { label: "Running", value: "running" },
  { label: "Succeeded", value: "succeeded" },
  { label: "Failed", value: "failed" },
  { label: "Cancelled", value: "cancelled" },
];

export function RunsPage() {
  const [filter, setFilter] = useState<RunStatus | undefined>(undefined);
  const runs = useRuns(filter);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            Runs
          </h1>
          <p className="mt-1 text-sm text-slate-400">
            History of every session turn. Start new work from a session.
          </p>
        </div>
        <StatusSummary />
      </div>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50">
        <div className="flex flex-wrap items-center gap-1 border-b border-slate-800 px-3 py-2">
          <ToggleGroup
            type="single"
            value={filter ?? "all"}
            onValueChange={(value) => {
              if (!value) return;
              setFilter(value === "all" ? undefined : (value as RunStatus));
            }}
            className="flex flex-wrap items-center gap-1"
          >
            {FILTERS.map((entry) => (
              <ToggleGroupItem
                key={entry.label}
                value={entry.value ?? "all"}
              >
                {entry.label}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <span className="ml-auto text-xs text-slate-500">
            {runs.data ? `${runs.data.total} total` : ""}
          </span>
        </div>

        {runs.isLoading && (
          <p className="px-4 py-8 text-center text-sm text-slate-500">
            Loading runs…
          </p>
        )}
        {runs.isError && (
          <p className="px-4 py-8 text-center text-sm text-rose-300">
            Could not load runs: {String(runs.error)}
          </p>
        )}
        {runs.data && runs.data.items.length === 0 && (
          <div className="px-4 py-12 text-center">
            <p className="text-sm font-medium text-slate-300">No runs yet</p>
            <p className="mt-1 text-sm text-slate-500">
              Open a session to send the first turn.
            </p>
            <Link
              to="/sessions"
              className="mt-3 inline-block text-sm text-cyan-400 hover:underline"
            >
              Go to sessions
            </Link>
          </div>
        )}

        <ul className="divide-y divide-slate-800">
          {runs.data?.items.map((run) => (
            <li key={run.id}>
              <Link
                to={`/runs/${run.id}`}
                className="flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-slate-800/40 sm:flex-row sm:items-center sm:gap-4"
              >
                <div className="flex w-28 shrink-0 items-center">
                  <StatusBadge status={run.status} />
                </div>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm text-slate-200">{run.userPrompt ?? run.prompt}</p>
                  <p className="mt-0.5 text-xs text-slate-500">
                    {run.scheduledTaskId ? "scheduled · " : ""}
                    {run.model} · {formatRelative(run.createdAt)} ·{" "}
                    {formatTime(run.createdAt)}
                  </p>
                </div>
                <div className="flex items-center gap-2 text-xs text-slate-500">
                  {isActiveStatus(run.status) && (
                    <span className="text-cyan-400">live</span>
                  )}
                  <span className="font-mono text-[11px] text-slate-500">
                    {run.id.slice(0, 8)}
                  </span>
                </div>
              </Link>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}

function StatusSummary() {
  const runs = useRuns();
  const active =
    runs.data?.items.filter((run) => isActiveStatus(run.status)).length ?? 0;
  return (
    <div className="flex items-center gap-3 text-xs text-slate-500">
      <span className="inline-flex items-center gap-1.5">
        <span
          className={`h-1.5 w-1.5 rounded-full ${active > 0 ? "bg-cyan-400" : "bg-slate-600"}`}
        />
        {active > 0 ? `${active} active` : "idle"}
      </span>
    </div>
  );
}
