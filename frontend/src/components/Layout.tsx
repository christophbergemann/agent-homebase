import { NavLink, Outlet } from "react-router-dom";
import { useHealth } from "../hooks";

function HealthDot() {
  const { data, isLoading, isError } = useHealth();
  const connected = data?.docker.connected ?? false;
  const image = data?.docker.imagePresent ?? false;
  const ok = !isError && connected && image;
  const label = isLoading
    ? "Checking Docker…"
    : isError
      ? "Backend unreachable"
      : !connected
        ? "Docker daemon unreachable"
        : !image
          ? "Runtime image missing"
          : "Docker and runtime image ready";
  return (
    <span
      title={label}
      className={`inline-flex items-center gap-2 rounded-full border px-2.5 py-1 text-xs ${
        ok
          ? "border-emerald-800 bg-emerald-950/60 text-emerald-300"
          : "border-amber-800 bg-amber-950/60 text-amber-300"
      }`}
    >
      <span
        className={`h-1.5 w-1.5 rounded-full ${ok ? "bg-emerald-400" : "bg-amber-400"}`}
      />
      {ok ? "Ready" : isLoading ? "Checking" : "Attention"}
    </span>
  );
}

const navClass = ({ isActive }: { isActive: boolean }) =>
  `whitespace-nowrap rounded-md px-2.5 py-1.5 text-sm font-medium transition-colors ${
    isActive
      ? "bg-slate-800 text-white"
      : "text-slate-400 hover:bg-slate-900 hover:text-slate-200"
  }`;

export function Layout() {
  return (
    <div className="min-h-screen">
      <header className="sticky top-0 z-20 border-b border-slate-800/80 bg-slate-950/80 backdrop-blur">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-3">
          <div className="flex min-w-0 items-center gap-6">
            <NavLink to="/" className="flex shrink-0 items-center gap-2.5">
              <span className="grid h-7 w-7 place-items-center rounded-md border border-cyan-800/80 bg-cyan-950/60 font-mono text-sm font-bold text-cyan-300 shadow-[0_0_18px_-6px_rgba(34,197,94,0.7)]">
                H
              </span>
              <span className="whitespace-nowrap font-mono text-sm font-semibold uppercase tracking-[0.12em] text-slate-100">
                Agent Homebase
              </span>
            </NavLink>
            <nav className="flex flex-wrap items-center gap-1">
              <NavLink to="/" end className={navClass}>
                Runs
              </NavLink>
              <NavLink to="/sessions" className={navClass}>
                Sessions
              </NavLink>
              <NavLink to="/tasks" className={navClass}>
                Tasks
              </NavLink>
              <NavLink to="/schedules" className={navClass}>
                Scheduled
              </NavLink>
              <NavLink to="/queue" className={navClass}>
                Queue
              </NavLink>
              <NavLink to="/settings" className={navClass}>
                Settings
              </NavLink>
            </nav>
          </div>
          <HealthDot />
        </div>
      </header>
      <main className="mx-auto max-w-6xl px-4 py-8">
        <Outlet />
      </main>
      <footer className="mx-auto max-w-6xl px-4 pb-8 font-mono text-[11px] uppercase tracking-wide text-slate-500">
        Local control plane · one container per turn · loopback only
      </footer>
    </div>
  );
}
