import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { QueuePage } from "../pages/QueuePage";
import {
  useCancelRun,
  usePauseQueue,
  useQueue,
  useQueueSettings,
  useResumeQueue,
} from "../hooks";

vi.mock("../hooks", () => ({
  useQueue: vi.fn(),
  useQueueSettings: vi.fn(),
  usePauseQueue: vi.fn(),
  useResumeQueue: vi.fn(),
  useCancelRun: vi.fn(),
}));

function queueData(overrides: Record<string, unknown> = {}) {
  const timestamp = new Date().toISOString();
  return {
    paused: false,
    maxParallelism: 2,
    runningCount: 1,
    slotsAvailable: 1,
    queued: [
      {
        position: 1,
        sessionId: "session-12345678",
        enqueuedAt: timestamp,
        run: {
          id: "run-queued",
          prompt: "Build the waiting page",
          model: "test-model",
          status: "queued",
          exitCode: null,
          error: null,
          createdAt: timestamp,
          startedAt: null,
          finishedAt: null,
          sessionId: "session-12345678",
          turnIndex: 2,
          queuePosition: 1,
          enqueuedAt: timestamp,
        },
      },
    ],
    running: [
      {
        id: "run-running",
        prompt: "Execute the current turn",
        model: "test-model",
        status: "running",
        exitCode: null,
        error: null,
        createdAt: timestamp,
        startedAt: timestamp,
        finishedAt: null,
        sessionId: "session-87654321",
        turnIndex: 1,
      },
    ],
    ...overrides,
  };
}

function mockHooks(queueOverrides: Record<string, unknown> = {}) {
  vi.mocked(useQueue).mockReturnValue({
    data: queueData(queueOverrides),
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useQueueSettings).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(usePauseQueue).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useResumeQueue).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useCancelRun).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
}

function renderPage() {
  return render(
    <MemoryRouter>
      <QueuePage />
    </MemoryRouter>,
  );
}

describe("QueuePage", () => {
  it("shows positions, running turns, and controls", () => {
    mockHooks();
    renderPage();

    expect(screen.getByText("Build the waiting page")).toBeInTheDocument();
    expect(screen.getByText("Execute the current turn")).toBeInTheDocument();
    expect(screen.getAllByText("1").length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Pause queue" })).toBeInTheDocument();
  });

  it("pauses the queue", () => {
    mockHooks();
    const pause = vi.fn();
    vi.mocked(usePauseQueue).mockReturnValue({
      mutate: pause,
      isPending: false,
      error: null,
    } as never);
    renderPage();

    fireEvent.click(screen.getByRole("button", { name: "Pause queue" }));
    expect(pause).toHaveBeenCalled();
  });

  it("saves a new parallelism value", () => {
    mockHooks();
    const save = vi.fn();
    vi.mocked(useQueueSettings).mockReturnValue({
      mutate: save,
      isPending: false,
      error: null,
    } as never);
    renderPage();

    const input = screen.getByRole("spinbutton");
    fireEvent.change(input, { target: { value: "4" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(save).toHaveBeenCalledWith({ maxParallelism: 4 });
  });

  it("shows a paused empty queue", () => {
    mockHooks({ paused: true, runningCount: 0, queued: [], running: [] });
    renderPage();

    expect(screen.getByText("Paused")).toBeInTheDocument();
    expect(screen.getByText("Nothing is waiting. Add a turn from a session to queue work.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Resume queue" })).toBeInTheDocument();
  });
});
