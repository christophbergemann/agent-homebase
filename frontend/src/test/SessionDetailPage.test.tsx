import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { SessionDetailPage } from "../pages/SessionDetailPage";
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

vi.mock("../hooks", () => ({
  useSession: vi.fn(),
  useRun: vi.fn(),
  useArtifactText: vi.fn(),
  useCreateTurn: vi.fn(),
  useDeleteSession: vi.fn(),
  useSessionFiles: vi.fn(),
  useUploadSessionFile: vi.fn(),
  useDeleteSessionFile: vi.fn(),
  useProviderModels: vi.fn(),
}));

function sessionData() {
  const timestamp = new Date().toISOString();
  return {
    id: "session-1",
    title: "Session title",
    turnCount: 2,
    lastActivity: timestamp,
    hasActiveTurn: false,
    latestTurnId: "turn-2",
    latestTurnStatus: "succeeded",
    skills: ["firecrawl"],
    createdAt: timestamp,
    updatedAt: timestamp,
    turns: [
      {
        id: "turn-1",
        prompt: "First prompt",
        model: "test-model",
        status: "succeeded",
        exitCode: 0,
        error: null,
        createdAt: timestamp,
        startedAt: timestamp,
        finishedAt: timestamp,
        sessionId: "session-1",
        turnIndex: 1,
      },
      {
        id: "turn-2",
        prompt: "Second prompt",
        model: "test-model",
        status: "succeeded",
        exitCode: 0,
        error: null,
        createdAt: timestamp,
        startedAt: timestamp,
        finishedAt: timestamp,
        sessionId: "session-1",
        turnIndex: 2,
      },
    ],
  };
}

function mockHooks(
  runOverrides: Record<string, unknown> = {},
  sessionOverrides: Record<string, unknown> = {},
) {
  vi.mocked(useSession).mockReturnValue({
    data: { ...sessionData(), ...sessionOverrides },
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useRun).mockReturnValue({
    data: {
      id: "turn-2",
      prompt: "Second prompt",
      model: "test-model",
      status: "succeeded",
      exitCode: 0,
      error: null,
      createdAt: new Date().toISOString(),
      startedAt: new Date().toISOString(),
      finishedAt: new Date().toISOString(),
      sessionId: "session-1",
      turnIndex: 2,
      artifacts: [
        {
          relativePath: "index.html",
          sizeBytes: 20,
          sha256: "abc",
          skipped: false,
        },
      ],
      ...runOverrides,
    },
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useArtifactText).mockReturnValue({
    data: undefined,
    isLoading: false,
  } as never);
  vi.mocked(useCreateTurn).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useDeleteSession).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useSessionFiles).mockReturnValue({
    data: { items: [] },
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useUploadSessionFile).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useDeleteSessionFile).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useProviderModels).mockReturnValue({
    data: { items: [] },
    isLoading: false,
    isError: false,
  } as never);
}

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/sessions/session-1"]}>
      <Routes>
        <Route path="/sessions/:id" element={<SessionDetailPage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe("SessionDetailPage", () => {
  it("shows the latest turn site and history", () => {
    mockHooks();
    renderPage();

    expect(screen.getByText("Session title")).toBeInTheDocument();
    expect(screen.getByText("firecrawl")).toBeInTheDocument();
    expect(screen.getByTitle("Run site")).toHaveAttribute(
      "sandbox",
      "allow-scripts allow-downloads",
    );
    expect(
      screen.getByRole("combobox", { name: "Turn history" }),
    ).toHaveValue("turn-2");
    expect(
      screen.getByPlaceholderText(/Ask for a change/),
    ).toBeInTheDocument();
  });

  it("shows the built output first and the agent response in a secondary tab", () => {
    mockHooks({
      artifacts: [
        {
          relativePath: "index.html",
          sizeBytes: 20,
          sha256: "abc",
          skipped: false,
        },
        {
          relativePath: "response.md",
          sizeBytes: 10,
          sha256: "def",
          skipped: false,
        },
      ],
    });
    vi.mocked(useArtifactText).mockReturnValue({
      data: "Agent notes",
      isLoading: false,
    } as never);

    renderPage();

    expect(screen.getByRole("tab", { name: "Built output" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    const responseTab = screen.getByRole("tab", { name: "Agent response" });
    fireEvent.mouseDown(responseTab);
    fireEvent.click(responseTab);
    expect(screen.getByText("Agent notes")).toBeInTheDocument();
  });

  it("loads the response text even when the turn also captured a site", () => {
    mockHooks({
      artifacts: [
        {
          relativePath: "index.html",
          sizeBytes: 20,
          sha256: "abc",
          skipped: false,
        },
        {
          relativePath: "response.md",
          sizeBytes: 10,
          sha256: "def",
          skipped: false,
        },
      ],
    });

    renderPage();

    expect(useArtifactText).toHaveBeenCalledWith("turn-2", "response.md", true);
  });

  it("falls back to response.md when there is no site", () => {
    mockHooks({
      artifacts: [
        {
          relativePath: "response.md",
          sizeBytes: 10,
          sha256: "def",
          skipped: false,
        },
      ],
    });
    vi.mocked(useArtifactText).mockReturnValue({
      data: "# Fallback text",
      isLoading: false,
    } as never);

    renderPage();

    expect(screen.getByText("Fallback text")).toBeInTheDocument();
    expect(screen.queryByTitle("Run site")).not.toBeInTheDocument();
  });

  it("shows a no-output state", () => {
    mockHooks({ artifacts: [] });
    renderPage();

    expect(
      screen.getByText("No text response was captured for this turn."),
    ).toBeInTheDocument();
  });

  it("lists attached files and removes one", () => {
    mockHooks();
    const remove = vi.fn();
    vi.mocked(useSessionFiles).mockReturnValue({
      data: {
        items: [
          {
            name: "brief.pdf",
            sizeBytes: 2048,
            modifiedAt: new Date().toISOString(),
          },
        ],
      },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useDeleteSessionFile).mockReturnValue({
      mutate: remove,
      isPending: false,
      error: null,
    } as never);

    renderPage();

    expect(screen.getByText("brief.pdf")).toBeInTheDocument();
    expect(screen.getByText(/2\.0 KB/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    expect(remove).toHaveBeenCalledWith("brief.pdf");
  });

  it("disables the composer while a turn is waiting", () => {
    const turns = sessionData().turns.map((turn) =>
      turn.id === "turn-2"
        ? { ...turn, status: "queued", queuePosition: 3 }
        : turn,
    );
    mockHooks(
      { status: "queued", queuePosition: 3, artifacts: [] },
      {
        hasActiveTurn: true,
        latestTurnStatus: "queued",
        queuedTurnId: "turn-2",
        queuedTurnPosition: 3,
        turns,
      },
    );
    renderPage();

    expect(
      screen.getByPlaceholderText(
        "Wait for the current turn to finish before sending another.",
      ),
    ).toBeDisabled();
    expect(
      screen.getByText(/A turn is waiting in the queue at position 3/),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Send turn" })).toBeDisabled();
  });
});
