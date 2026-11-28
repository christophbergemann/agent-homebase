import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { RunsPage } from "../pages/RunsPage";
import { useCreateRun, useProvider, useRuns } from "../hooks";

vi.mock("../hooks", () => ({
  useRuns: vi.fn(),
  useProvider: vi.fn(),
  useCreateRun: vi.fn(),
}));

describe("RunsPage", () => {
  it("renders an empty state", () => {
    vi.mocked(useRuns).mockReturnValue({
      data: { items: [], total: 0 },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useProvider).mockReturnValue({
      data: { configured: true, model: "test-model" },
      isLoading: false,
    } as never);
    vi.mocked(useCreateRun).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <RunsPage />
      </MemoryRouter>,
    );

    expect(screen.getByText("No runs yet")).toBeInTheDocument();
  });

  it("lists runs", () => {
    vi.mocked(useRuns).mockReturnValue({
      data: {
        total: 1,
        items: [
          {
            id: "run-123456789",
            prompt: "Summarize the release notes",
            model: "test-model",
            status: "succeeded",
            exitCode: 0,
            error: null,
            createdAt: new Date().toISOString(),
            startedAt: null,
            finishedAt: null,
          },
        ],
      },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useProvider).mockReturnValue({
      data: { configured: true, model: "test-model" },
      isLoading: false,
    } as never);
    vi.mocked(useCreateRun).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <RunsPage />
      </MemoryRouter>,
    );

    expect(screen.getByText("Summarize the release notes")).toBeInTheDocument();
    expect(screen.getByText("succeeded")).toBeInTheDocument();
  });
});
