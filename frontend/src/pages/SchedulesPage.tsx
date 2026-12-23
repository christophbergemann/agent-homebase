import { useState } from "react";
import type { FormEvent } from "react";
import { Link } from "react-router-dom";
import { ApiError } from "../api";
import {
  useCreateSchedule,
  useDeleteSchedule,
  useRunSchedule,
  useSchedules,
  useSkills,
  useTelegramSettings,
  useUpdateSchedule,
  useUpdateScheduleById,
} from "../hooks";
import { SkillPicker } from "../components/SkillPicker";
import { StatusBadge } from "../components/StatusBadge";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  Switch,
} from "../components/ui";
import { formatRelative, formatTime } from "../format";
import type {
  ScheduledTask,
  ScheduledTaskInput,
  ScheduleKind,
  TelegramMode,
} from "../types";

type IntervalUnit = "minutes" | "hours" | "days";

function intervalParts(minutes: number | null): {
  value: string;
  unit: IntervalUnit;
} {
  const total = minutes ?? 60;
  if (total % (24 * 60) === 0) {
    return { value: String(total / (24 * 60)), unit: "days" };
  }
  if (total % 60 === 0) {
    return { value: String(total / 60), unit: "hours" };
  }
  return { value: String(total), unit: "minutes" };
}

function toMinutes(value: string, unit: IntervalUnit): number {
  const amount = Number(value);
  const factor = unit === "days" ? 24 * 60 : unit === "hours" ? 60 : 1;
  return Number.isFinite(amount) ? amount * factor : 0;
}

function describeSchedule(task: ScheduledTask): string {
  if (task.scheduleKind === "daily") {
    return `Daily at ${task.atTime ?? "09:00"}`;
  }
  const minutes = task.intervalMinutes ?? 60;
  const { value, unit } = intervalParts(minutes);
  const label = unit === "days" ? "day" : unit === "hours" ? "hour" : "minute";
  const count = Number(value);
  return `Every ${value} ${label}${count === 1 ? "" : "s"}`;
}

function taskInput(
  task: ScheduledTask,
  overrides: Partial<ScheduledTaskInput> = {},
): ScheduledTaskInput {
  return {
    name: task.name,
    prompt: task.prompt,
    skills: task.skills,
    scheduleKind: task.scheduleKind,
    intervalMinutes: task.intervalMinutes ?? undefined,
    atTime: task.atTime ?? undefined,
    enabled: task.enabled,
    telegramMode: task.telegramMode,
    telegramFocus: task.telegramFocus,
    ...overrides,
  };
}

export function SchedulesPage() {
  const schedules = useSchedules();
  const skills = useSkills();
  const telegram = useTelegramSettings();
  const createSchedule = useCreateSchedule();
  const deleteSchedule = useDeleteSchedule();
  const runSchedule = useRunSchedule();
  const toggleSchedule = useUpdateScheduleById();
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<ScheduledTask | null>(null);
  const [name, setName] = useState("");
  const [prompt, setPrompt] = useState("");
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [kind, setKind] = useState<ScheduleKind>("interval");
  const [intervalValue, setIntervalValue] = useState("60");
  const [intervalUnit, setIntervalUnit] = useState<IntervalUnit>("minutes");
  const [atTime, setAtTime] = useState("09:00");
  const [enabled, setEnabled] = useState(true);
  const [telegramMode, setTelegramMode] = useState<TelegramMode>("off");
  const [telegramFocus, setTelegramFocus] = useState("");
  const updateSchedule = useUpdateSchedule(editing?.id ?? "");

  const pending = createSchedule.isPending || updateSchedule.isPending;
  const mutationError = editing ? updateSchedule.error : createSchedule.error;
  const errorMessage = mutationError
    ? mutationError instanceof ApiError
      ? mutationError.message
      : String(mutationError)
    : null;

  function toggleSkill(skillName: string) {
    setSelectedSkills((current) =>
      current.includes(skillName)
        ? current.filter((entry) => entry !== skillName)
        : [...current, skillName],
    );
  }

  function resetForm() {
    setName("");
    setPrompt("");
    setSelectedSkills([]);
    setKind("interval");
    setIntervalValue("60");
    setIntervalUnit("minutes");
    setAtTime("09:00");
    setEnabled(true);
    setTelegramMode("off");
    setTelegramFocus("");
  }

  function openCreate() {
    setEditing(null);
    resetForm();
    createSchedule.reset();
    updateSchedule.reset();
    setOpen(true);
  }

  function openEdit(task: ScheduledTask) {
    const parts = intervalParts(task.intervalMinutes);
    setEditing(task);
    setName(task.name);
    setPrompt(task.prompt);
    setSelectedSkills(task.skills);
    setKind(task.scheduleKind);
    setIntervalValue(parts.value);
    setIntervalUnit(parts.unit);
    setAtTime(task.atTime ?? "09:00");
    setEnabled(task.enabled);
    setTelegramMode(task.telegramMode);
    setTelegramFocus(task.telegramFocus);
    createSchedule.reset();
    updateSchedule.reset();
    setOpen(true);
  }

  function close() {
    setOpen(false);
    setEditing(null);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim() || !prompt.trim()) return;
    const input: ScheduledTaskInput = {
      name: name.trim(),
      prompt: prompt.trim(),
      skills: selectedSkills,
      scheduleKind: kind,
      intervalMinutes:
        kind === "interval" ? toMinutes(intervalValue, intervalUnit) : undefined,
      atTime: kind === "daily" ? atTime : undefined,
      enabled,
      telegramMode,
      telegramFocus: telegramMode === "important" ? telegramFocus.trim() : "",
    };
    try {
      if (editing) {
        await updateSchedule.mutateAsync(input);
      } else {
        await createSchedule.mutateAsync(input);
      }
      close();
    } catch {
      // Rendered inside the dialog.
    }
  }

  function toggleEnabled(task: ScheduledTask, next: boolean) {
    toggleSchedule.mutate({
      id: task.id,
      schedule: taskInput(task, { enabled: next }),
    });
  }

  function remove(task: ScheduledTask) {
    if (
      !window.confirm(
        `Delete the schedule "${task.name}"? Its workspace session is kept in Sessions.`,
      )
    ) {
      return;
    }
    deleteSchedule.mutate(task.id);
  }

  const telegramReady = telegram.data?.configured ?? false;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            Scheduled tasks
          </h1>
          <p className="mt-1 text-sm text-slate-400">
            Recurring low-priority runs with their own persistent workspace. Only
            one scheduled run executes at a time, and interactive turns go first.
          </p>
        </div>
        <div className="flex items-center gap-3">
          <Link
            to="/settings"
            className="text-xs text-cyan-400 hover:underline"
          >
            Telegram settings
          </Link>
          <Dialog
            open={open}
            onOpenChange={(next) => {
              if (!next) close();
              else setOpen(true);
            }}
          >
            <DialogTrigger asChild>
              <button
                type="button"
                onClick={openCreate}
                className="rounded-lg border border-cyan-800 bg-cyan-950/60 px-4 py-2 text-sm font-semibold text-cyan-200 transition-colors hover:border-cyan-600 hover:bg-cyan-900/60"
              >
                New schedule
              </button>
            </DialogTrigger>
            <DialogContent>
              <DialogTitle>
                {editing ? "Edit schedule" : "New scheduled task"}
              </DialogTitle>
              <DialogDescription>
                The prompt runs on the selected cadence in a persistent
                workspace, so documents and sites can be updated across runs.
              </DialogDescription>

              <form onSubmit={submit} className="mt-4 space-y-4">
                <label className="block">
                  <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                    Name
                  </span>
                  <input
                    value={name}
                    onChange={(event) => setName(event.target.value)}
                    placeholder="e.g. Daily market report"
                    autoFocus
                    className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                  />
                </label>

                <label className="block">
                  <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                    Prompt
                  </span>
                  <textarea
                    value={prompt}
                    onChange={(event) => setPrompt(event.target.value)}
                    rows={7}
                    placeholder="What should the agent do on each run?"
                    className="w-full resize-y rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                  />
                </label>

                <div>
                  <div className="mb-2 flex items-center justify-between gap-3">
                    <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
                      Tools
                    </span>
                    <span className="text-xs text-slate-500">
                      Applied to the schedule's session
                    </span>
                  </div>
                  <SkillPicker
                    skills={skills.data}
                    isLoading={skills.isLoading}
                    isError={skills.isError}
                    error={skills.error}
                    selected={selectedSkills}
                    onToggle={toggleSkill}
                  />
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  <label className="block">
                    <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                      Cadence
                    </span>
                    <select
                      value={kind}
                      onChange={(event) =>
                        setKind(event.target.value as ScheduleKind)
                      }
                      className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                    >
                      <option value="interval">Interval</option>
                      <option value="daily">Daily at</option>
                    </select>
                  </label>

                  {kind === "interval" ? (
                    <div>
                      <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                        Every
                      </span>
                      <div className="flex gap-2">
                        <input
                          type="number"
                          min={1}
                          value={intervalValue}
                          onChange={(event) =>
                            setIntervalValue(event.target.value)
                          }
                          className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                        />
                        <select
                          value={intervalUnit}
                          onChange={(event) =>
                            setIntervalUnit(event.target.value as IntervalUnit)
                          }
                          className="rounded-lg border border-line bg-field px-2 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                        >
                          <option value="minutes">minutes</option>
                          <option value="hours">hours</option>
                          <option value="days">days</option>
                        </select>
                      </div>
                    </div>
                  ) : (
                    <label className="block">
                      <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                        Run at (server time)
                      </span>
                      <input
                        type="time"
                        value={atTime}
                        onChange={(event) => setAtTime(event.target.value)}
                        className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                      />
                    </label>
                  )}
                </div>

                <div className="flex items-center gap-2 text-sm text-slate-300">
                  <Switch
                    aria-label="Enabled"
                    checked={enabled}
                    onCheckedChange={setEnabled}
                  />
                  Enabled
                </div>

                <label className="block">
                  <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                    Telegram
                  </span>
                  <select
                    value={telegramMode}
                    onChange={(event) =>
                      setTelegramMode(event.target.value as TelegramMode)
                    }
                    className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                  >
                    <option value="off">Do not send Telegram messages</option>
                    <option value="always">
                      Inform me after every run
                    </option>
                    <option value="important">
                      Inform me only on important updates
                    </option>
                  </select>
                </label>

                {telegramMode === "important" && (
                  <label className="block">
                    <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                      What counts as important?
                    </span>
                    <textarea
                      value={telegramFocus}
                      onChange={(event) =>
                        setTelegramFocus(event.target.value)
                      }
                      rows={3}
                      placeholder="e.g. a new tender matching our profile, a deadline change, or a price above 50k"
                      className="w-full resize-y rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                    />
                  </label>
                )}

                {telegramMode !== "off" && !telegramReady && (
                  <p className="rounded-lg border border-amber-900 bg-amber-950/30 px-3 py-2 text-xs text-amber-200">
                    Telegram is not configured yet. Save a bot token and chat id
                    under{" "}
                    <Link to="/settings" className="underline">
                      Settings
                    </Link>{" "}
                    to enable notifications.
                  </p>
                )}

                {errorMessage && (
                  <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
                    {errorMessage}
                  </p>
                )}

                <div className="flex items-center gap-3">
                  <button
                    type="submit"
                    disabled={pending || !name.trim() || !prompt.trim()}
                    className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:opacity-40"
                  >
                    {pending
                      ? "Saving…"
                      : editing
                        ? "Save schedule"
                        : "Create schedule"}
                  </button>
                  <button
                    type="button"
                    onClick={close}
                    className="rounded-lg border border-slate-700 px-3 py-2 text-sm text-slate-300 hover:border-slate-500"
                  >
                    Cancel
                  </button>
                </div>
              </form>
            </DialogContent>
          </Dialog>
        </div>
      </div>

      {schedules.isLoading && (
        <p className="text-sm text-slate-500">Loading schedules…</p>
      )}
      {schedules.isError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          Could not load schedules:{" "}
          {schedules.error instanceof ApiError
            ? schedules.error.message
            : String(schedules.error)}
        </p>
      )}
      {runSchedule.error && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {runSchedule.error instanceof ApiError
            ? runSchedule.error.message
            : String(runSchedule.error)}
        </p>
      )}
      {toggleSchedule.error && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {toggleSchedule.error instanceof ApiError
            ? toggleSchedule.error.message
            : String(toggleSchedule.error)}
        </p>
      )}
      {deleteSchedule.error && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {deleteSchedule.error instanceof ApiError
            ? deleteSchedule.error.message
            : String(deleteSchedule.error)}
        </p>
      )}

      {schedules.data && schedules.data.items.length === 0 && (
        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-6">
          <h2 className="text-sm font-semibold text-slate-200">
            No scheduled tasks yet
          </h2>
          <p className="mt-1 text-sm text-slate-500">
            Create a recurring task for reports, tender checks, or periodic site
            updates. It runs in the background with low priority.
          </p>
        </section>
      )}

      {schedules.data && schedules.data.items.length > 0 && (
        <div className="space-y-3">
          {schedules.data.items.map((task) => (
            <article
              key={task.id}
              className="rounded-xl border border-slate-800 bg-slate-900/50 p-4"
            >
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="text-sm font-semibold text-slate-100">
                      {task.name}
                    </h2>
                    {task.lastStatus && (
                      <StatusBadge status={task.lastStatus} />
                    )}
                    {!task.enabled && (
                      <span className="rounded-full border border-slate-700 bg-slate-950/60 px-2 py-0.5 text-[10px] text-slate-400">
                        paused
                      </span>
                    )}
                    {task.telegramMode !== "off" && (
                      <span className="rounded-full border border-cyan-800 bg-cyan-950/40 px-2 py-0.5 text-[10px] text-cyan-300">
                        {task.telegramMode === "always"
                          ? "Telegram every run"
                          : "Telegram on important updates"}
                      </span>
                    )}
                  </div>
                  <p className="mt-1 text-xs text-slate-500">
                    {describeSchedule(task)}
                    {task.nextRunAt && task.enabled
                      ? ` · next ${formatTime(task.nextRunAt)} (${formatRelative(task.nextRunAt)})`
                      : ""}
                    {task.lastRunAt
                      ? ` · last ${formatRelative(task.lastRunAt)}`
                      : ""}
                  </p>
                  {task.lastError && (
                    <p className="mt-1 text-xs text-amber-300">
                      {task.lastError}
                    </p>
                  )}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <Switch
                    aria-label={`Enable ${task.name}`}
                    checked={task.enabled}
                    onCheckedChange={(value) => toggleEnabled(task, value)}
                  />
                  <button
                    type="button"
                    onClick={() => runSchedule.mutate(task.id)}
                    disabled={runSchedule.isPending}
                    className="rounded-lg border border-slate-700 px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-cyan-700 hover:text-cyan-200 disabled:opacity-40"
                  >
                    {runSchedule.isPending ? "Queueing…" : "Run now"}
                  </button>
                  {task.sessionId && (
                    <Link
                      to={`/sessions/${task.sessionId}`}
                      className="text-xs text-cyan-400 hover:underline"
                    >
                      Open session
                    </Link>
                  )}
                  <button
                    type="button"
                    onClick={() => openEdit(task)}
                    className="text-xs text-cyan-400 hover:underline"
                  >
                    Edit
                  </button>
                  <button
                    type="button"
                    onClick={() => remove(task)}
                    disabled={deleteSchedule.isPending}
                    className="text-xs text-slate-500 hover:text-rose-300 disabled:opacity-40"
                  >
                    Delete
                  </button>
                </div>
              </div>

              {task.skills.length > 0 && (
                <div className="mt-2 flex flex-wrap gap-1">
                  {task.skills.map((skill) => (
                    <span
                      key={skill}
                      className="rounded-full border border-slate-700 bg-slate-950/60 px-2 py-0.5 text-[10px] text-slate-400"
                    >
                      {skill}
                    </span>
                  ))}
                </div>
              )}

              <details className="mt-2">
                <summary className="cursor-pointer text-xs text-slate-500 hover:text-slate-300">
                  Prompt
                </summary>
                <pre className="mt-2 max-h-48 overflow-auto whitespace-pre-wrap rounded-lg border border-slate-800 bg-slate-950/60 p-3 font-mono text-[11px] leading-relaxed text-slate-300">
                  {task.prompt}
                </pre>
              </details>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
