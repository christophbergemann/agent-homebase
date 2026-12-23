import { useEffect, useRef, useState } from "react";
import type { DragEvent, FormEvent } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { ApiError, api } from "../api";
import {
  useArtifactText,
  useCreateTurn,
  useDeleteSession,
  useDeleteSessionFile,
  useProviderModels,
  useRun,
  useSession,
  useSessionFiles,
  useUploadSessionFile,
} from "../hooks";
import { findSiteEntry, isActiveStatus } from "../types";
import { Markdown } from "../components/Markdown";
import { SitePreview } from "../components/SitePreview";
import { StatusBadge } from "../components/StatusBadge";
import {
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
} from "../components/ui";
import { formatBytes, formatTime } from "../format";

export function SessionDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const sessionQuery = useSession(id);
  const session = sessionQuery.data;
  const turns = session?.turns ?? [];
  const latestTurnId = session?.latestTurnId ?? turns[turns.length - 1]?.id;

  const [selectedTurnId, setSelectedTurnId] = useState<string | undefined>();
  const [followLatest, setFollowLatest] = useState(true);
  const [prompt, setPrompt] = useState("");
  const [model, setModel] = useState("");
  const [outputView, setOutputView] = useState<"site" | "response">("site");

  useEffect(() => {
    if (followLatest && latestTurnId) {
      setSelectedTurnId(latestTurnId);
    }
  }, [followLatest, latestTurnId]);

  const activeTurnId = selectedTurnId ?? latestTurnId;
  const turnQuery = useRun(activeTurnId);
  const turn = turnQuery.data;
  const active = turn ? isActiveStatus(turn.status) : (session?.hasActiveTurn ?? false);
  const site = findSiteEntry(turn?.artifacts);
  const response = turn?.artifacts?.find(
    (artifact) => artifact.relativePath === "response.md" && !artifact.skipped,
  );

  useEffect(() => {
    setOutputView(site ? "site" : "response");
  }, [activeTurnId, Boolean(site)]);
  const responseText = useArtifactText(
    activeTurnId ?? "",
    response?.relativePath,
    Boolean(response) && !active,
  );
  const createTurn = useCreateTurn(id ?? "");
  const providerModels = useProviderModels(true);
  const deleteSession = useDeleteSession(id ?? "");
  const filesQuery = useSessionFiles(id);
  const uploadFile = useUploadSessionFile(id ?? "");
  const deleteFile = useDeleteSessionFile(id ?? "");
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [uploading, setUploading] = useState(false);
  const [draggingFiles, setDraggingFiles] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  if (!id) return null;
  if (sessionQuery.isLoading) {
    return <p className="text-sm text-slate-500">Loading session…</p>;
  }
  if (sessionQuery.isError || !session) {
    return (
      <div className="rounded-xl border border-rose-900 bg-rose-950/30 p-6">
        <p className="text-sm text-rose-200">
          Could not load session:{" "}
          {sessionQuery.error instanceof ApiError
            ? sessionQuery.error.message
            : String(sessionQuery.error)}
        </p>
        <Link to="/sessions" className="mt-3 inline-block text-sm text-cyan-400">
          Back to sessions
        </Link>
      </div>
    );
  }

  const queuedTurn = turns.find((entry) => entry.status === "queued");
  const sessionBusy = session.hasActiveTurn;
  const actionError =
    createTurn.error instanceof ApiError
      ? createTurn.error.message
      : createTurn.error
        ? String(createTurn.error)
        : deleteSession.error instanceof ApiError
          ? deleteSession.error.message
          : deleteSession.error
            ? String(deleteSession.error)
            : null;

  async function send(event: FormEvent) {
    event.preventDefault();
    if (!prompt.trim() || sessionBusy) return;
    setNotice(null);
    await createTurn.mutateAsync({
      prompt: prompt.trim(),
      model: model.trim() || undefined,
    });
    setPrompt("");
    setFollowLatest(true);
    setSelectedTurnId(undefined);
    setNotice("Turn added to the queue.");
  }

  async function remove() {
    if (!window.confirm("Delete this session, its workspace, and its state?")) {
      return;
    }
    await deleteSession.mutateAsync();
    navigate("/sessions");
  }

  async function addFiles(selected: File[]) {
    if (!id || selected.length === 0) return;
    setUploading(true);
    try {
      for (const file of selected) {
        await uploadFile.mutateAsync(file);
      }
    } catch {
      // The mutation error is rendered in the files panel.
    } finally {
      setUploading(false);
    }
  }

  function handleDragOver(event: DragEvent<HTMLElement>) {
    if (!event.dataTransfer.types.includes("Files")) return;
    event.preventDefault();
    setDraggingFiles(true);
  }

  function handleFileDrop(event: DragEvent<HTMLElement>) {
    if (event.dataTransfer.files.length === 0) return;
    event.preventDefault();
    setDraggingFiles(false);
    void addFiles(Array.from(event.dataTransfer.files));
  }

  const fileError =
    uploadFile.error instanceof ApiError
      ? uploadFile.error.message
      : uploadFile.error
        ? String(uploadFile.error)
        : deleteFile.error instanceof ApiError
          ? deleteFile.error.message
          : deleteFile.error
            ? String(deleteFile.error)
            : filesQuery.error instanceof ApiError
              ? filesQuery.error.message
              : filesQuery.error
                ? String(filesQuery.error)
                : null;
  const attachedFiles = filesQuery.data?.items ?? [];

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0">
          <Link
            to="/sessions"
            className="text-xs font-medium text-slate-500 hover:text-slate-300"
          >
            ← All sessions
          </Link>
          <div className="mt-2 flex flex-wrap items-center gap-3">
            <h1 className="truncate text-xl font-semibold text-white">
              {session.title}
            </h1>
            {session.latestTurnStatus && (
              <StatusBadge status={session.latestTurnStatus} />
            )}
            {session.origin === "scheduled" && (
              <span className="rounded-full border border-slate-700 bg-slate-950/60 px-2 py-0.5 text-[10px] uppercase tracking-wide text-slate-300">
                Scheduled
              </span>
            )}
            {session.taskName && (
              <span className="rounded-full border border-cyan-800 bg-cyan-950/50 px-2 py-0.5 text-[10px] uppercase tracking-wide text-cyan-200">
                Task · {session.taskName}
              </span>
            )}
            {(session.skills ?? []).map((skill) => (
              <span
                key={skill}
                className="rounded-full border border-cyan-900 bg-cyan-950/30 px-2 py-0.5 text-[10px] uppercase tracking-wide text-cyan-300"
              >
                {skill}
              </span>
            ))}
          </div>
          <p className="mt-1 text-sm text-slate-500">
            {session.turnCount} turn{session.turnCount === 1 ? "" : "s"} · updated{" "}
            {formatTime(session.updatedAt)}
          </p>
        </div>
        <button
          type="button"
          onClick={remove}
          disabled={deleteSession.isPending || session.hasActiveTurn}
          title={
            session.hasActiveTurn
              ? "Cancel or finish active turns before deleting"
              : undefined
          }
          className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm font-medium text-slate-300 hover:border-rose-700 hover:text-rose-300 disabled:cursor-not-allowed disabled:opacity-40"
        >
          {deleteSession.isPending ? "Deleting…" : "Delete session"}
        </button>
      </div>

      {actionError && (
        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
          {actionError}
        </p>
      )}
      {notice && (
        <p className="rounded-lg border border-slate-700 bg-slate-950/60 px-3 py-2 text-sm text-slate-300">
          {notice}
        </p>
      )}

      {turns.length > 1 && (
        <div className="flex flex-wrap items-center gap-2 text-xs text-slate-500">
          <span className="uppercase tracking-wide">History</span>
          <select
            aria-label="Turn history"
            value={selectedTurnId ?? latestTurnId ?? ""}
            onChange={(event) => {
              setSelectedTurnId(event.target.value);
              setFollowLatest(event.target.value === latestTurnId);
            }}
            className="rounded-lg border border-line bg-field px-2 py-1 text-xs text-slate-200"
          >
            {turns.map((entry) => (
              <option key={entry.id} value={entry.id}>
                #{entry.turnIndex ?? "?"} · {entry.status} ·{" "}
                {(entry.userPrompt ?? entry.prompt).slice(0, 48)}
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => {
              setFollowLatest(true);
              setSelectedTurnId(latestTurnId);
            }}
            className="rounded-md px-2 py-1 text-cyan-400 hover:bg-slate-800/60"
          >
            Latest
          </button>
          {queuedTurn && (
            <span className="text-amber-300">queued</span>
          )}
        </div>
      )}

      {turns.length === 0 ? (
        <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-8 text-center">
          <p className="text-sm font-medium text-slate-300">
            This session has no turns yet.
          </p>
          <p className="mt-1 text-sm text-slate-500">
            Send the first prompt below; the session title follows it.
          </p>
        </section>
      ) : (
        <section className="space-y-3">
          <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 text-xs text-slate-500">
                <span>
                  Turn #{turn?.turnIndex ?? "?"}
                </span>
                {turn && <StatusBadge status={turn.status} />}
                {turn?.queuePosition != null && (
                  <span className="text-amber-300">
                    queue position {turn.queuePosition}
                  </span>
                )}
                <span className="text-slate-500">
                  {turn?.model ?? ""}
                </span>
              </div>
              {turn && (
                <Link
                  to={`/runs/${turn.id}`}
                  className="text-xs text-cyan-400 hover:underline"
                >
                  Open full run
                </Link>
              )}
            </div>
            <p className="mt-2 whitespace-pre-wrap text-sm text-slate-200">
              {turn?.userPrompt ??
                turn?.prompt ??
                turns.find((entry) => entry.id === activeTurnId)?.userPrompt ??
                turns.find((entry) => entry.id === activeTurnId)?.prompt}
            </p>
          </div>

          {active ? (
            <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-8 text-center text-sm text-slate-500">
              The result will appear here when this turn finishes.
            </div>
          ) : (
            <Tabs
              value={outputView}
              onValueChange={(value) =>
                setOutputView(value as "site" | "response")
              }
              className="space-y-3"
            >
              <TabsList aria-label="Turn output">
                <TabsTrigger value="site">Built output</TabsTrigger>
                <TabsTrigger value="response">Agent response</TabsTrigger>
              </TabsList>

              <TabsContent value="site">
                {site ? (
                  <SitePreview runId={turn!.id} />
                ) : (
                  <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-8 text-center">
                    <p className="text-sm font-medium text-slate-300">
                      No website was captured for this turn.
                    </p>
                    <p className="mt-1 text-sm text-slate-500">
                      The agent may have produced only a text response.
                    </p>
                    {response && (
                      <button
                        type="button"
                        onClick={() => setOutputView("response")}
                        className="mt-3 text-sm text-cyan-400 hover:underline"
                      >
                        View the agent response
                      </button>
                    )}
                  </div>
                )}
              </TabsContent>

              <TabsContent value="response">
                {response ? (
                  <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-5">
                    <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
                      Agent response
                    </h2>
                    <p className="mt-1 text-xs text-slate-500">
                      The agent’s written summary. The built output is the
                      primary deliverable.
                    </p>
                    <div className="mt-3">
                      {responseText.data !== undefined ? (
                        <Markdown>{responseText.data}</Markdown>
                      ) : responseText.isError ? (
                        <p className="rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
                          Could not load the agent response.
                        </p>
                      ) : (
                        <p className="text-sm text-slate-500">
                          Loading response…
                        </p>
                      )}
                    </div>
                  </section>
                ) : (
                  <div className="rounded-xl border border-slate-800 bg-slate-900/50 p-8 text-center text-sm text-slate-500">
                    No text response was captured for this turn.
                  </div>
                )}
              </TabsContent>
            </Tabs>
          )}
        </section>
      )}

      <section
        className={`rounded-xl border bg-slate-900/50 p-5 transition-colors ${
          draggingFiles ? "border-cyan-600" : "border-slate-800"
        }`}
        onDragOver={handleDragOver}
        onDragLeave={() => setDraggingFiles(false)}
        onDrop={handleFileDrop}
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="text-xs font-semibold uppercase tracking-wide text-slate-500">
              Session files
            </h2>
            <p className="mt-1 text-xs text-slate-500">
              Attachments are available to the agent at{" "}
              <code className="font-mono text-cyan-300">/workspace/files</code>{" "}
              in every turn. Drop files here or add them below.
            </p>
          </div>
          <div className="flex items-center gap-2">
            <input
              ref={fileInputRef}
              type="file"
              multiple
              className="hidden"
              onChange={(event) => {
                const selected = Array.from(event.target.files ?? []);
                event.target.value = "";
                void addFiles(selected);
              }}
            />
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              disabled={uploading}
              className="rounded-lg border border-slate-700 px-3 py-1.5 text-sm text-slate-200 transition-colors hover:border-cyan-700 hover:text-cyan-200 disabled:opacity-40"
            >
              {uploading ? "Uploading…" : "Add files"}
            </button>
          </div>
        </div>

        {fileError && (
          <p className="mt-3 rounded-lg border border-rose-900 bg-rose-950/40 px-3 py-2 text-sm text-rose-200">
            {fileError}
          </p>
        )}
        {filesQuery.isLoading && (
          <p className="mt-3 text-sm text-slate-500">Loading files…</p>
        )}
        {!filesQuery.isLoading && attachedFiles.length === 0 && (
          <p className="mt-3 text-sm text-slate-500">
            No files attached. Add a document, spreadsheet, image, audio file,
            or archive.
          </p>
        )}
        {attachedFiles.length > 0 && (
          <ul className="mt-3 divide-y divide-slate-800">
            {attachedFiles.map((file) => (
              <li
                key={file.name}
                className="flex flex-wrap items-center gap-3 py-2"
              >
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm text-slate-200">{file.name}</p>
                  <p className="text-[11px] text-slate-500">
                    {formatBytes(file.sizeBytes)}
                    {file.modifiedAt
                      ? ` · added ${formatTime(file.modifiedAt)}`
                      : ""}
                  </p>
                </div>
                <a
                  href={api.sessionFileUrl(id, file.name)}
                  download={file.name}
                  className="text-xs text-cyan-400 hover:underline"
                >
                  Download
                </a>
                <button
                  type="button"
                  onClick={() => deleteFile.mutate(file.name)}
                  disabled={deleteFile.isPending}
                  className="text-xs text-slate-500 transition-colors hover:text-rose-300 disabled:opacity-40"
                >
                  Remove
                </button>
              </li>
            ))}
          </ul>
        )}
        {draggingFiles && (
          <p className="mt-3 rounded-lg border border-dashed border-cyan-700 bg-cyan-950/20 px-3 py-2 text-sm text-cyan-200">
            Drop files to attach them to this session.
          </p>
        )}
      </section>

      <form
        onSubmit={send}
        onDragOver={handleDragOver}
        onDragLeave={() => setDraggingFiles(false)}
        onDrop={handleFileDrop}
        className={`space-y-3 rounded-xl border bg-slate-900/50 p-5 transition-colors ${
          draggingFiles ? "border-cyan-600" : "border-slate-800"
        }`}
      >
        <label className="block">
          <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
            Follow-up prompt
          </span>
          <textarea
            value={prompt}
            onChange={(event) => setPrompt(event.target.value)}
            rows={4}
            disabled={sessionBusy}
            placeholder={
              sessionBusy
                ? "Wait for the current turn to finish before sending another."
                : "Ask for a change, a fix, or the next step."
            }
            className="w-full resize-y rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500 disabled:cursor-not-allowed disabled:opacity-60"
          />
        </label>
        <div className="flex flex-col gap-3 sm:flex-row sm:items-end">
          <label className="block flex-1">
            <span className="mb-1.5 block text-xs font-medium uppercase tracking-wide text-slate-500">
              Model override (optional)
            </span>
            {(providerModels.data?.items ?? []).length > 0 ? (
              <select
                aria-label="Model override"
                value={model}
                onChange={(event) => setModel(event.target.value)}
                className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none focus:border-cyan-500"
              >
                <option value="">Provider default</option>
                {model &&
                  !(providerModels.data?.items ?? []).includes(model) && (
                    <option value={model}>{model}</option>
                  )}
                {providerModels.data?.items.map((entry) => (
                  <option key={entry} value={entry}>
                    {entry}
                  </option>
                ))}
              </select>
            ) : (
              <input
                aria-label="Model override"
                value={model}
                onChange={(event) => setModel(event.target.value)}
                placeholder="provider default"
                className="w-full rounded-lg border border-line bg-field px-3 py-2 text-sm text-slate-100 outline-none placeholder:text-slate-500 focus:border-cyan-500"
              />
            )}
          </label>
          <button
            type="submit"
            disabled={sessionBusy || !prompt.trim() || createTurn.isPending}
            className="rounded-lg bg-cyan-600 px-4 py-2 text-sm font-semibold text-white transition-colors hover:bg-cyan-500 disabled:cursor-not-allowed disabled:opacity-40"
          >
            {createTurn.isPending ? "Queueing…" : "Send turn"}
          </button>
        </div>
        {sessionBusy && (
          <p className="text-xs text-amber-300">
            {queuedTurn
              ? `A turn is waiting in the queue${
                  session.queuedTurnPosition != null
                    ? ` at position ${session.queuedTurnPosition}`
                    : ""
                }. Wait for it to finish before sending another.`
              : "This session is running a turn. Wait for it to finish before sending another."}
          </p>
        )}
      </form>
    </div>
  );
}
