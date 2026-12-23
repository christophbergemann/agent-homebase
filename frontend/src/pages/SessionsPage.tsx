import { useRef, useState } from "react";
import type { FormEvent } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ApiError, api } from "../api";
import {
  useCreateSession,
  useCreateTurn,
  useSessions,
  useSkills,
  useTasks,
} from "../hooks";
import { formatBytes, formatRelative } from "../format";
import { StatusBadge } from "../components/StatusBadge";
import { SkillPicker } from "../components/SkillPicker";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "../components/ui";

export function SessionsPage() {
  const navigate = useNavigate();
  const sessions = useSessions();
  const skills = useSkills();
  const tasks = useTasks();
  const createSession = useCreateSession();
  const [newSessionOpen, setNewSessionOpen] = useState(false);
  const [firstMessage, setFirstMessage] = useState("");
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const [selectedTaskId, setSelectedTaskId] = useState("");
  const [attachedFiles, setAttachedFiles] = useState<File[]>([]);
  const [createdSessionId, setCreatedSessionId] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);
  const attachInputRef = useRef<HTMLInputElement | null>(null);
  const createTurn = useCreateTurn(createdSessionId ?? "");

  const selectedTask = tasks.data?.items.find(
    (task) => task.id === selectedTaskId,
  );
  const pending = starting || createSession.isPending || createTurn.isPending;
  const unconfiguredSkills = (skills.data ?? [])
    .filter(
      (skill) => selectedSkills.includes(skill.name) && !skill.configured,
    )
    .map((skill) => skill.name);
  const blockedByKey = unconfiguredSkills.length > 0;
  const actionError = createSession.error ?? createTurn.error;
  const errorMessage = actionError
    ? actionError instanceof ApiError
      ? actionError.message
      : String(actionError)
    : null;

  function toggleSkill(name: string) {
    setSelectedSkills((current) =>
      current.includes(name)
        ? current.filter((entry) => entry !== name)
        : [...current, name],
    );
  }

  function resetDraft() {
    setFirstMessage("");
    setSelectedSkills([]);
    setSelectedTaskId("");
    setAttachedFiles([]);
    setCreatedSessionId(null);
    setStarting(false);
    createSession.reset();
    createTurn.reset();
  }

  function chooseTask(taskId: string) {
    setSelectedTaskId(taskId);
    const task = tasks.data?.items.find((entry) => entry.id === taskId);
    if (task) setSelectedSkills(task.skills);
  }

  function addAttachments(selected: FileList | null) {
    const files = Array.from(selected ?? []);
    if (files.length === 0) return;
    setAttachedFiles((current) => {
      const known = new Set(current.map((file) => `${file.name}:${file.size}`));
      return [
        ...current,
        ...files.filter((file) => !known.has(`${file.name}:${file.size}`)),
      ];
    });
  }

  async function create(event: FormEvent) {
    event.preventDefault();
    const prompt = firstMessage.trim();
    if (!prompt || blockedByKey) return;
    setStarting(true);
    try {
      let sessionId = createdSessionId;
      if (!sessionId) {
        const session = await createSession.mutateAsync({
          skills: selectedSkills,
          taskId: selectedTaskId || undefined,
        });
        sessionId = session.id;
        setCreatedSessionId(sessionId);
      }
      for (const file of attachedFiles) {
        await api.uploadSessionFile(sessionId, file);
        setAttachedFiles((current) =>
          current.filter((entry) => entry !== file),
        );
      }
      await createTurn.mutateAsync({ prompt, sessionId });
      setNewSessionOpen(false);
      resetDraft();
      navigate(`/sessions/${sessionId}`);
    } catch {
      // The mutation error is rendered inside the dialog.
    } finally {
      setStarting(false);
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            Sessions
          </h1>
          <p className="mt-1 text-sm text-slate-400">
            Persistent conversations. Each turn runs in a fresh container,
            keeps the session workspace and state, and waits in the queue when
            all slots are busy.
          </p>
        </div>
        <Dialog
          open={newSessionOpen}
          onOpenChange={(open) => {
            setNewSessionOpen(open);
            if (!open) resetDraft();
          }}
        >
          <DialogTrigger asChild>
            <button
              type="button"
              className="rounded-lg border border-cyan-800 bg-cyan-950/60 px-4 py-2 text-sm font-semibold text-cyan-200 transition-colors hover:border-cyan-600 hover:bg-cyan-900/60"
            >
              New session
            </button>
          </DialogTrigger>
          <DialogContent>
            <DialogTitle>Start a session</DialogTitle>
            <DialogDescription>
              Describe what you want in your first message. The session title is
              derived from it, and skills are fixed for the life of the
              session.
            </DialogDescription>

            <form onSubmit={create} className="mt-4 space-y-4">
              <div>
                <div className="mb-2 flex items-center justify-between gap-3">
                  <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
                    Task (optional)
                  </span>
                  <Link
                    to="/tasks"
                    className="text-xs text-cyan-400 hover:underline"
                  >
                    Manage tasks
                  </Link>
                </div>
                <select
                  value={selectedTaskId}
                  onChange={(event) => chooseTask(event.target.value)}
                  className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
                >
                  <option value="">No task — just my message</option>
                  {tasks.data?.items.map((task) => (
                    <option key={task.id} value={task.id}>
                      {task.name}
                    </option>
                  ))}
                </select>
                {tasks.isError && (
                  <p className="mt-2 text-xs text-rose-300">
                    Could not load tasks: {String(tasks.error)}
                  </p>
                )}
                {selectedTask && (
                  <div className="mt-2 rounded-lg border border-slate-800 bg-slate-950/40 p-3">
                    <p className="text-xs text-slate-400">
                      {selectedTask.description ||
                        "The task instructions are prepended to your first message."}
                    </p>
                    <details className="mt-2">
                      <summary className="cursor-pointer text-xs text-slate-500 hover:text-slate-300">
                        Preview task instructions
                      </summary>
                      <pre className="mt-2 max-h-40 overflow-auto whitespace-pre-wrap font-mono text-[11px] leading-relaxed text-slate-300">
                        {selectedTask.instructions}
                      </pre>
                    </details>
                  </div>
                )}
              </div>

              <label className="block">
                <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                  First message
                </span>
                <textarea
                  value={firstMessage}
                  onChange={(event) => setFirstMessage(event.target.value)}
                  placeholder="e.g. Research igus' RBTX platform and build a briefing site"
                  rows={4}
                  autoFocus
                  className="w-full resize-y rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                />
                <span className="mt-1.5 block text-xs text-slate-500">
                  {selectedTask
                    ? "The task instructions are prepended to this message, then the session starts."
                    : "The session starts as soon as you submit this message."}
                </span>
              </label>

              <div>
                <div className="mb-2 flex items-center justify-between gap-3">
                  <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
                    Skills
                  </span>
                  <Link
                    to="/settings"
                    className="text-xs text-cyan-400 hover:underline"
                  >
                    Configure skill keys
                  </Link>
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

              <div>
                <div className="mb-2 flex items-center justify-between gap-3">
                  <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
                    Attachments (optional)
                  </span>
                  <button
                    type="button"
                    onClick={() => attachInputRef.current?.click()}
                    disabled={starting}
                    className="text-xs text-cyan-400 hover:underline disabled:opacity-40"
                  >
                    Add files
                  </button>
                </div>
                <input
                  ref={attachInputRef}
                  type="file"
                  multiple
                  className="hidden"
                  onChange={(event) => {
                    addAttachments(event.target.files);
                    event.target.value = "";
                  }}
                />
                {attachedFiles.length === 0 ? (
                  <p className="text-xs text-slate-500">
                    Files are copied to /workspace/files for the agent in every
                    turn.
                  </p>
                ) : (
                  <ul className="space-y-1">
                    {attachedFiles.map((file, index) => (
                      <li
                        key={`${file.name}:${file.size}:${index}`}
                        className="flex items-center gap-2 rounded-lg border border-slate-800 bg-slate-950/40 px-3 py-1.5"
                      >
                        <span className="min-w-0 flex-1 truncate text-xs text-slate-200">
                          {file.name}
                        </span>
                        <span className="text-[11px] text-slate-500">
                          {formatBytes(file.size)}
                        </span>
                        <button
                          type="button"
                          onClick={() =>
                            setAttachedFiles((current) =>
                              current.filter((entry) => entry !== file),
                            )
                          }
                          disabled={starting}
                          className="text-xs text-slate-500 hover:text-rose-300 disabled:opacity-40"
                        >
                          Remove
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

              {blockedByKey && (
                <p className="rounded-lg border border-amber-900 bg-amber-950/30 px-3 py-2 text-xs text-amber-200">
                  {unconfiguredSkills.join(", ")} needs an API key.{" "}
                  <Link to="/settings" className="underline">
                    Configure it in Settings
                  </Link>{" "}
                  before starting a session with it.
                </p>
              )}

              {errorMessage && (
                <div className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
                  <p>
                    {createdSessionId
                      ? "Session created, but the first turn could not be queued: "
                      : "Could not start the session: "}
                    {errorMessage}
                  </p>
                  {createdSessionId && (
                    <Link
                      to={`/sessions/${createdSessionId}`}
                      className="mt-1 inline-block text-xs font-medium text-cyan-300 hover:underline"
                    >
                      Open the session without the message
                    </Link>
                  )}
                </div>
              )}

              <button
                type="submit"
                disabled={pending || !firstMessage.trim() || blockedByKey}
                className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:opacity-40"
              >
                {pending ? "Starting…" : "Start session"}
              </button>
            </form>
          </DialogContent>
        </Dialog>
      </div>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50">
        <div className="flex items-center justify-between border-b border-slate-800 px-4 py-2">
          <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
            All sessions
          </h2>
          <span className="text-xs text-slate-500">
            {sessions.data ? `${sessions.data.items.length} total` : ""}
          </span>
        </div>

        {sessions.isLoading && (
          <p className="px-4 py-8 text-center text-sm text-slate-500">
            Loading sessions…
          </p>
        )}
        {sessions.isError && (
          <p className="px-4 py-8 text-center text-sm text-rose-300">
            Could not load sessions: {String(sessions.error)}
          </p>
        )}
        {sessions.data && sessions.data.items.length === 0 && (
          <div className="px-4 py-12 text-center">
            <p className="text-sm font-medium text-slate-300">No sessions yet</p>
            <p className="mt-1 text-sm text-slate-500">
              Start one with a first message; the title follows it.
            </p>
          </div>
        )}

        <ul className="divide-y divide-slate-800">
          {sessions.data?.items.map((session) => (
            <li key={session.id}>
              <Link
                to={`/sessions/${session.id}`}
                className="flex flex-col gap-2 px-4 py-3 transition-colors hover:bg-slate-800/40 sm:flex-row sm:items-center sm:gap-4"
              >
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm font-medium text-slate-200">
                    {session.title}
                  </p>
                  {session.taskName && (
                    <p className="mt-0.5 truncate text-[11px] text-cyan-300">
                      Task · {session.taskName}
                    </p>
                  )}
                  <p className="mt-0.5 text-xs text-slate-500">
                    {session.turnCount} turn{session.turnCount === 1 ? "" : "s"} ·{" "}
                    {session.lastActivity
                      ? formatRelative(session.lastActivity)
                      : "no activity"}
                  </p>
                  {(session.skills ?? []).length > 0 && (
                    <div className="mt-1 flex flex-wrap gap-1">
                      {(session.skills ?? []).map((skill) => (
                        <span
                          key={skill}
                          className="rounded-full border border-slate-700 bg-slate-950/60 px-2 py-0.5 text-[10px] text-slate-400"
                        >
                          {skill}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-3">
                  {session.latestTurnStatus && (
                    <StatusBadge status={session.latestTurnStatus} />
                  )}
                  {session.latestTurnStatus === "queued" ? (
                    <span className="text-xs text-amber-300">waiting</span>
                  ) : (
                    session.hasActiveTurn && (
                      <span className="text-xs text-cyan-400">live</span>
                    )
                  )}
                  <span className="font-mono text-[11px] text-slate-500">
                    {session.id.slice(0, 8)}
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
