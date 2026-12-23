import { Link, useNavigate, useParams } from "react-router-dom";
import { ApiError, api } from "../api";
import {
  useArtifactText,
  useCancelRun,
  useDeleteRun,
  useRun,
  useRunLogs,
} from "../hooks";
import { findSiteEntry, isActiveStatus } from "../types";
import { StatusBadge } from "../components/StatusBadge";
import { Markdown } from "../components/Markdown";
import { SitePreview } from "../components/SitePreview";
import { formatBytes, formatTime } from "../format";

function duration(start: string | null, end: string | null): string {
  if (!start) return "—";
  const from = new Date(start).getTime();
  const to = end ? new Date(end).getTime() : Date.now();
  if (Number.isNaN(from) || Number.isNaN(to)) return "—";
  const seconds = Math.max(0, Math.round((to - from) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  return `${minutes}m ${rest}s`;
}

export function RunDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const runQuery = useRun(id);
  const run = runQuery.data;
  const active = run ? isActiveStatus(run.status) : false;
  const site = findSiteEntry(run?.artifacts);
  const response = run?.artifacts?.find(
    (artifact) => artifact.relativePath === "response.md" && !artifact.skipped,
  );
  const responseText = useArtifactText(
    id ?? "",
    response?.relativePath,
    Boolean(response) && !site,
  );
  const logs = useRunLogs(id ?? "", active);
  const cancel = useCancelRun(id ?? "");
  const remove = useDeleteRun(id ?? "");

  if (!id) return null;
  if (runQuery.isLoading) {
    return <p className="text-sm text-slate-500">Loading run…</p>;
  }
  if (runQuery.isError || !run) {
    return (
      <div className="rounded-xl border border-rose-900 bg-rose-950/30 p-6">
        <p className="text-sm text-rose-200">
          Could not load run:{" "}
          {runQuery.error instanceof ApiError
            ? runQuery.error.message
            : String(runQuery.error)}
        </p>
        <Link to="/" className="mt-3 inline-block text-sm text-cyan-400">
          Back to runs
        </Link>
      </div>
    );
  }

  const actionError =
    cancel.error instanceof ApiError
      ? cancel.error.message
      : cancel.error
        ? String(cancel.error)
        : null;

  async function onDelete() {
    if (!window.confirm("Delete this run and all captured files?")) return;
    await remove.mutateAsync();
    navigate("/");
  }

  const artifacts = (run.artifacts ?? []).slice().sort((a, b) => {
    if (a.relativePath === "index.html") return -1;
    if (b.relativePath === "index.html") return 1;
    if (a.relativePath === "response.md") return -1;
    if (b.relativePath === "response.md") return 1;
    return a.relativePath.localeCompare(b.relativePath);
  });

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <Link
            to="/"
            className="text-xs font-medium text-slate-500 hover:text-slate-300"
          >
            ← All runs
          </Link>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <h1 className="font-mono text-xl font-semibold text-white">
              {run.id.slice(0, 12)}
            </h1>
            <StatusBadge status={run.status} />
          </div>
          <p className="mt-1 text-sm text-slate-500">
            {run.model} · created {formatTime(run.createdAt)}
            {run.sessionId && (
              <>
                {" · "}
                <Link
                  to={`/sessions/${run.sessionId}`}
                  className="text-cyan-400 hover:underline"
                >
                  session
                </Link>
                {run.turnIndex != null && ` · turn #${run.turnIndex}`}
              </>
            )}
          </p>
        </div>
        <div className="flex items-center gap-2">
          {active && (
            <button
              type="button"
              onClick={() => cancel.mutate()}
              disabled={cancel.isPending || run.status === "cancelling"}
              className="rounded-lg border border-amber-800 bg-amber-950/40 px-3 py-1.5 text-sm font-medium text-amber-200 hover:border-amber-600 disabled:opacity-40"
            >
              {run.status === "cancelling"
                ? "Cancelling…"
                : cancel.isPending
                  ? "Cancelling…"
                  : "Cancel run"}
            </button>
          )}
          {!active && (
            <button
              type="button"
              onClick={onDelete}
              disabled={remove.isPending}
              className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-300 hover:border-rose-700 hover:text-rose-300 disabled:opacity-40"
            >
              {remove.isPending ? "Deleting…" : "Delete"}
            </button>
          )}
        </div>
      </div>

      {actionError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {actionError}
        </p>
      )}
      {run.error && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          <span className="font-semibold">Run error:</span> {run.error}
        </p>
      )}

      <section className="grid gap-3 rounded-xl border border-slate-800 bg-slate-900/50 p-4 text-sm sm:grid-cols-3 lg:grid-cols-6">
        <Meta label="Model" value={run.model} mono />
        <Meta label="Exit code" value={run.exitCode ?? "—"} mono />
        <Meta label="Started" value={formatTime(run.startedAt)} />
        <Meta label="Finished" value={formatTime(run.finishedAt)} />
        <Meta label="Duration" value={duration(run.startedAt, run.finishedAt)} />
        <Meta label="Artifacts" value={String(artifacts.length)} />
      </section>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
        <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
          Prompt
        </h2>
        <pre className="mt-2 whitespace-pre-wrap break-words font-sans text-sm text-slate-200">
          {run.userPrompt ?? run.prompt}
        </pre>
        {run.userPrompt && (
          <details className="mt-3">
            <summary className="cursor-pointer text-xs text-slate-500 hover:text-slate-300">
              Full prompt sent to the agent
            </summary>
            <pre className="mt-2 max-h-72 overflow-auto whitespace-pre-wrap rounded-lg border border-slate-800 bg-slate-950/60 p-3 font-mono text-[11px] leading-relaxed text-slate-300">
              {run.prompt}
            </pre>
          </details>
        )}
      </section>

      {site && !active ? (
        <SitePreview runId={run.id} />
      ) : (
        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
          <div className="flex items-center justify-between gap-3">
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              {active ? "Site" : "Text response"}
            </h2>
            {!active && response && (
              <a
                href={api.artifactUrl(run.id, response.relativePath)}
                className="text-xs text-cyan-400 hover:underline"
                download
              >
                Download response.md
              </a>
            )}
          </div>
          <div className="mt-3">
            {active && (
              <p className="text-sm text-slate-500">
                The site will appear here when the run finishes.
              </p>
            )}
            {!active && response && responseText.isLoading && (
              <p className="text-sm text-slate-500">Loading response…</p>
            )}
            {!active && response && responseText.data !== undefined && (
              <Markdown>{responseText.data}</Markdown>
            )}
            {!active && !response && (
              <p className="text-sm text-slate-500">
                No site or text response was captured for this run.
              </p>
            )}
          </div>
        </section>
      )}

      <div className="grid gap-6 lg:grid-cols-2">
        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
            Artifacts
          </h2>
          {artifacts.length === 0 ? (
            <p className="mt-3 text-sm text-slate-500">No files captured.</p>
          ) : (
            <ul className="mt-3 divide-y divide-slate-800">
              {artifacts.map((artifact) => (
                <li
                  key={artifact.relativePath}
                  className="flex items-center justify-between gap-3 py-2"
                >
                  <div className="min-w-0">
                    <p className="truncate font-mono text-xs text-slate-200">
                      {artifact.relativePath}
                    </p>
                    <p className="text-[11px] text-slate-500">
                      {formatBytes(artifact.sizeBytes)}
                      {artifact.skipped ? " · skipped (limit)" : ""}
                    </p>
                  </div>
                  {artifact.skipped ? (
                    <span className="text-xs text-slate-500">not captured</span>
                  ) : (
                    <a
                      href={api.artifactUrl(run.id, artifact.relativePath)}
                      download
                      className="shrink-0 text-xs text-cyan-400 hover:underline"
                    >
                      Download
                    </a>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
          <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
            Timeline
          </h2>
          <ol className="mt-3 space-y-2">
            {(run.events ?? []).map((event) => (
              <li key={event.id} className="flex gap-3 text-xs">
                <span className="w-20 shrink-0 text-slate-500">
                  {formatTime(event.createdAt)}
                </span>
                <span
                  className={`font-mono ${event.kind === "error" ? "text-rose-300" : "text-slate-400"}`}
                >
                  {event.kind}
                </span>
                <span className="min-w-0 flex-1 break-words text-slate-300">
                  {event.message}
                </span>
              </li>
            ))}
            {(run.events ?? []).length === 0 && (
              <li className="text-sm text-slate-500">No events recorded.</li>
            )}
          </ol>
        </section>
      </div>

      <details className="rounded-xl border border-slate-800 bg-slate-900/50 p-5" open={!active}>
        <summary className="cursor-pointer text-xs font-semibold uppercase tracking-wide text-slate-500">
          Container logs
        </summary>
        <pre className="mt-3 max-h-96 overflow-auto rounded-lg bg-slate-950 p-3 font-mono text-xs leading-relaxed text-slate-200">
          {logs.data && logs.data.length > 0
            ? logs.data
            : logs.isLoading
              ? "Loading logs…"
              : "No logs captured."}
        </pre>
      </details>
    </div>
  );
}

function Meta({
  label,
  value,
  mono,
}: {
  label: string;
  value: string | number;
  mono?: boolean;
}) {
  return (
    <div>
      <p className="text-[11px] uppercase tracking-wide text-slate-500">
        {label}
      </p>
      <p className={`mt-0.5 text-slate-200 ${mono ? "font-mono text-xs" : ""}`}>
        {value}
      </p>
    </div>
  );
}
