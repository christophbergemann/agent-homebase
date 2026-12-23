import type { RunStatus } from "../types";

const STYLES: Record<RunStatus, string> = {
  queued: "border-slate-600 bg-slate-800 text-slate-300",
  preparing: "border-cyan-800 bg-cyan-950 text-cyan-300",
  starting: "border-cyan-800 bg-cyan-950 text-cyan-300",
  running: "border-cyan-600 bg-cyan-950 text-cyan-200",
  cancelling: "border-amber-700 bg-amber-950 text-amber-300",
  succeeded: "border-emerald-700 bg-emerald-950 text-emerald-300",
  failed: "border-rose-700 bg-rose-950 text-rose-300",
  cancelled: "border-slate-600 bg-slate-900 text-slate-400",
};

export function StatusBadge({ status }: { status: RunStatus }) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium capitalize ${STYLES[status]}`}
    >
      {status === "running" && (
        <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-current" />
      )}
      {status}
    </span>
  );
}
