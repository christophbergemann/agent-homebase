import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { RunDetailPage } from "../pages/RunDetailPage";
import {
  useArtifactText,
  useCancelRun,
  useDeleteRun,
  useRun,
  useRunLogs,
} from "../hooks";

vi.mock("../hooks", () => ({
  useRun: vi.fn(),
  useArtifactText: vi.fn(),
  useRunLogs: vi.fn(),
  useCancelRun: vi.fn(),
  useDeleteRun: vi.fn(),
}));

function run(overrides: Record<string, unknown> = {}) {
  const timestamp = new Date().toISOString();
  return {
    id: "run-1",
    prompt: "Write a haiku",
    model: "test-model",
    status: "succeeded",
    exitCode: 0,
    error: null,
    createdAt: timestamp,
    startedAt: timestamp,
    finishedAt: timestamp,
    events: [
      { id: 1, kind: "status", message: "succeeded", createdAt: timestamp },
    ],
    artifacts: [],
    ...overrides,
  };
}

function mockRun(value: ReturnType<typeof run>, active = false) {
  vi.mocked(useRun).mockReturnValue({
    data: value,
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useArtifactText).mockReturnValue({
    data: undefined,
    isLoading: false,
  } as never);
  vi.mocked(useRunLogs).mockReturnValue({
    data: active ? "" : "log line",
    isLoading: false,
  } as never);
  vi.mocked(useCancelRun).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useDeleteRun).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
  } as never);
}

function renderPage() {
  return render(
    <MemoryRouter initialEntries={["/runs/run-1"]}>
      <Routes>
        <Route path="/runs/:id" element={<RunDetailPage />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe("RunDetailPage", () => {
  it("renders a sandboxed iframe for a captured site", () => {
    mockRun(
      run({
        artifacts: [
          {
            relativePath: "index.html",
            sizeBytes: 20,
            sha256: "abc",
            skipped: false,
          },
          {
            relativePath: "response.md",
            sizeBytes: 12,
            sha256: "def",
            skipped: false,
          },
        ],
      }),
    );

    renderPage();

    const iframe = screen.getByTitle("Run site");
    expect(iframe.tagName).toBe("IFRAME");
    expect(iframe).toHaveAttribute(
      "sandbox",
      "allow-scripts allow-downloads",
    );
    expect(iframe).toHaveAttribute("referrerpolicy", "no-referrer");
    expect(iframe).toHaveAttribute("src", "/api/runs/run-1/site/");
    expect(screen.getByText("Open in new tab")).toBeInTheDocument();
  });

  it("expands the site preview", () => {
    mockRun(
      run({
        artifacts: [
          {
            relativePath: "index.html",
            sizeBytes: 20,
            sha256: "abc",
            skipped: false,
          },
        ],
      }),
    );

    renderPage();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));

    expect(screen.getByRole("button", { name: "Close" })).toBeInTheDocument();
    expect(screen.getByTitle("Run site")).toHaveAttribute(
      "sandbox",
      "allow-scripts allow-downloads",
    );
  });

  it("falls back to the Markdown response for legacy runs", () => {
    mockRun(
      run({
        artifacts: [
          {
            relativePath: "response.md",
            sizeBytes: 12,
            sha256: "abc",
            skipped: false,
          },
        ],
      }),
    );
    vi.mocked(useArtifactText).mockReturnValue({
      data: "# Hello from the agent",
      isLoading: false,
    } as never);

    renderPage();

    expect(screen.getByText("Hello from the agent")).toBeInTheDocument();
    expect(screen.queryByTitle("Run site")).not.toBeInTheDocument();
  });

  it("shows a waiting state while the run is active", () => {
    mockRun(run({ status: "running", exitCode: null, finishedAt: null }), true);

    renderPage();

    expect(
      screen.getByText("The site will appear here when the run finishes."),
    ).toBeInTheDocument();
  });

  it("shows a no-output state when nothing was captured", () => {
    mockRun(run());

    renderPage();

    expect(
      screen.getByText(
        "No site or text response was captured for this run.",
      ),
    ).toBeInTheDocument();
  });
});
