import { useState } from "react";
import type { FormEvent } from "react";
import { ApiError } from "../api";
import {
  useCreateTask,
  useDeleteTask,
  useSkills,
  useTasks,
  useUpdateTask,
} from "../hooks";
import { SkillPicker } from "../components/SkillPicker";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
} from "../components/ui";
import type { Task } from "../types";

const STARTERS: Array<Omit<Task, "id" | "createdAt" | "updatedAt">> = [
  {
    name: "Generate a report",
    description:
      "Research a topic and turn it into a structured report site.",
    instructions:
      "Create a well-researched report about the topic below.\n\n" +
      "Include an executive summary, key findings with sources, relevant data, and a clear " +
      "conclusion. Build the report as a self-contained website with readable sections, " +
      "tables, and citations.\n\nTopic:",
    skills: ["firecrawl"],
  },
  {
    name: "Public tender analysis",
    description:
      "Summarize a public tender and surface the commercial requirements.",
    instructions:
      "Analyze the public tender below and produce a structured summary:\n" +
      "- What is being procured, and what is the scope?\n" +
      "- How long does it run, and how large is it?\n" +
      "- Fixed price or time and materials?\n" +
      "- Which technologies and standards are required?\n" +
      "- What reference projects are required?\n" +
      "- Deadlines, submission requirements, and evaluation criteria?\n" +
      "- Commercial or delivery risks?\n\nTender:",
    skills: [],
  },
];

export function TasksPage() {
  const tasks = useTasks();
  const skills = useSkills();
  const createTask = useCreateTask();
  const deleteTask = useDeleteTask();
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<Task | null>(null);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [instructions, setInstructions] = useState("");
  const [selectedSkills, setSelectedSkills] = useState<string[]>([]);
  const updateTask = useUpdateTask(editing?.id ?? "");

  const pending = createTask.isPending || updateTask.isPending;
  const mutationError = editing ? updateTask.error : createTask.error;
  const errorMessage = mutationError
    ? mutationError instanceof ApiError
      ? mutationError.message
      : String(mutationError)
    : null;
  const deleteError = deleteTask.error;
  const listError = tasks.error;

  function toggleSkill(skillName: string) {
    setSelectedSkills((current) =>
      current.includes(skillName)
        ? current.filter((entry) => entry !== skillName)
        : [...current, skillName],
    );
  }

  function openCreate(prefill?: (typeof STARTERS)[number]) {
    setEditing(null);
    setName(prefill?.name ?? "");
    setDescription(prefill?.description ?? "");
    setInstructions(prefill?.instructions ?? "");
    setSelectedSkills(prefill?.skills ?? []);
    createTask.reset();
    updateTask.reset();
    setOpen(true);
  }

  function openEdit(task: Task) {
    setEditing(task);
    setName(task.name);
    setDescription(task.description);
    setInstructions(task.instructions);
    setSelectedSkills(task.skills);
    createTask.reset();
    updateTask.reset();
    setOpen(true);
  }

  function close() {
    setOpen(false);
    setEditing(null);
    createTask.reset();
    updateTask.reset();
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim() || !instructions.trim()) return;
    const input = {
      name: name.trim(),
      description: description.trim() || undefined,
      instructions: instructions.trim(),
      skills: selectedSkills,
    };
    try {
      if (editing) {
        await updateTask.mutateAsync(input);
      } else {
        await createTask.mutateAsync(input);
      }
      setOpen(false);
      setEditing(null);
    } catch {
      // The mutation error is rendered inside the dialog.
    }
  }

  function remove(task: Task) {
    if (!window.confirm(`Delete the task "${task.name}"?`)) return;
    deleteTask.mutate(task.id);
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            Tasks
          </h1>
          <p className="mt-1 text-sm text-slate-400">
            Reusable task briefs. When you start a session from a task, its
            instructions are prepended to your first message and its skills are
            pre-selected.
          </p>
        </div>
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
              onClick={() => openCreate()}
              className="rounded-lg border border-cyan-800 bg-cyan-950/60 px-4 py-2 text-sm font-semibold text-cyan-200 transition-colors hover:border-cyan-600 hover:bg-cyan-900/60"
            >
              New task
            </button>
          </DialogTrigger>
          <DialogContent>
            <DialogTitle>{editing ? "Edit task" : "New task"}</DialogTitle>
            <DialogDescription>
              The instructions are prepended to the first message of a session.
              Skills are pre-selected when the task is chosen.
            </DialogDescription>

            <form onSubmit={submit} className="mt-4 space-y-4">
              <label className="block">
                <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                  Name
                </span>
                <input
                  value={name}
                  onChange={(event) => setName(event.target.value)}
                  placeholder="e.g. Public tender analysis"
                  autoFocus
                  className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                />
              </label>

              <label className="block">
                <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                  Description (optional)
                </span>
                <input
                  value={description}
                  onChange={(event) => setDescription(event.target.value)}
                  placeholder="A short hint shown when picking a task"
                  className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                />
              </label>

              <label className="block">
                <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
                  Task instructions
                </span>
                <textarea
                  value={instructions}
                  onChange={(event) => setInstructions(event.target.value)}
                  rows={7}
                  placeholder="What should the agent do with the session message? End with a lead-in such as 'Tender:' or 'Topic:' if the message is appended below."
                  className="w-full resize-y rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
                />
              </label>

              <div>
                <div className="mb-2 flex items-center justify-between gap-3">
                  <span className="text-xs font-medium uppercase tracking-wide text-slate-500">
                    Pre-selected skills
                  </span>
                  <span className="text-xs text-slate-500">
                    Adjustable per session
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

              {errorMessage && (
                <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
                  {errorMessage}
                </p>
              )}

              <div className="flex items-center gap-3">
                <button
                  type="submit"
                  disabled={pending || !name.trim() || !instructions.trim()}
                  className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:opacity-40"
                >
                  {pending
                    ? "Saving…"
                    : editing
                      ? "Save task"
                      : "Create task"}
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

      {tasks.isLoading && (
        <p className="text-sm text-slate-500">Loading tasks…</p>
      )}
      {tasks.isError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          Could not load tasks:{" "}
          {listError instanceof ApiError ? listError.message : String(listError)}
        </p>
      )}
      {deleteError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {deleteError instanceof ApiError
            ? deleteError.message
            : String(deleteError)}
        </p>
      )}

      {tasks.data && tasks.data.items.length === 0 && (
        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-6">
          <h2 className="text-sm font-semibold text-slate-200">
            No tasks yet
          </h2>
          <p className="mt-1 text-sm text-slate-500">
            Create a reusable task brief, or start from one of these examples.
          </p>
          <div className="mt-4 grid gap-3 md:grid-cols-2">
            {STARTERS.map((starter) => (
              <button
                key={starter.name}
                type="button"
                onClick={() => openCreate(starter)}
                className="rounded-lg border border-slate-800 bg-slate-950/40 p-4 text-left transition-colors hover:border-cyan-800 hover:bg-cyan-950/20"
              >
                <span className="block text-sm font-medium text-slate-200">
                  {starter.name}
                </span>
                <span className="mt-1 block text-xs text-slate-500">
                  {starter.description}
                </span>
                <span className="mt-3 block text-xs text-cyan-300">
                  Use this template →
                </span>
              </button>
            ))}
          </div>
        </section>
      )}

      {tasks.data && tasks.data.items.length > 0 && (
        <div className="grid gap-3 md:grid-cols-2">
          {tasks.data.items.map((task) => (
            <article
              key={task.id}
              className="flex flex-col rounded-xl border border-slate-800 bg-slate-900/50 p-4"
            >
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <h2 className="truncate text-sm font-semibold text-slate-100">
                    {task.name}
                  </h2>
                  {task.description && (
                    <p className="mt-1 text-xs text-slate-500">
                      {task.description}
                    </p>
                  )}
                </div>
                <div className="flex shrink-0 items-center gap-2">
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
                    disabled={deleteTask.isPending}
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

              <details className="mt-3">
                <summary className="cursor-pointer text-xs text-slate-500 hover:text-slate-300">
                  Task instructions
                </summary>
                <pre className="mt-2 max-h-56 overflow-auto whitespace-pre-wrap rounded-lg border border-slate-800 bg-slate-950/60 p-3 font-mono text-[11px] leading-relaxed text-slate-300">
                  {task.instructions}
                </pre>
              </details>
            </article>
          ))}
        </div>
      )}
    </div>
  );
}
