import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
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

describe("RunDetailPage", () => {
  it("renders the captured response and artifacts", () => {
    vi.mocked(useRun).mockReturnValue({
      data: {
        id: "run-1",
        prompt: "Write a haiku",
        model: "test-model",
        status: "succeeded",
        exitCode: 0,
        error: null,
        createdAt: new Date().toISOString(),
        startedAt: new Date().toISOString(),
        finishedAt: new Date().toISOString(),
        events: [
          {
            id: 1,
            kind: "status",
            message: "succeeded",
            createdAt: new Date().toISOString(),
          },
        ],
        artifacts: [
          {
            relativePath: "response.md",
            sizeBytes: 12,
            sha256: "abc",
            skipped: false,
          },
        ],
      },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useArtifactText).mockReturnValue({
      data: "# Hello from the agent",
      isLoading: false,
    } as never);
    vi.mocked(useRunLogs).mockReturnValue({ data: "log line", isLoading: false } as never);
    vi.mocked(useCancelRun).mockReturnValue({ mutate: vi.fn(), isPending: false, error: null } as never);
    vi.mocked(useDeleteRun).mockReturnValue({ mutateAsync: vi.fn(), isPending: false, error: null } as never);

    render(
      <MemoryRouter initialEntries={["/runs/run-1"]}>
        <Routes>
          <Route path="/runs/:id" element={<RunDetailPage />} />
        </Routes>
      </MemoryRouter>,
    );

    expect(screen.getByText("Hello from the agent")).toBeInTheDocument();
    expect(screen.getByText("response.md")).toBeInTheDocument();
    expect(screen.getAllByText("succeeded").length).toBeGreaterThan(0);
  });
});
