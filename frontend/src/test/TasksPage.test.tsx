import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { TasksPage } from "../pages/TasksPage";
import {
  useCreateTask,
  useDeleteTask,
  useSkills,
  useTasks,
  useUpdateTask,
} from "../hooks";

vi.mock("../hooks", () => ({
  useTasks: vi.fn(),
  useSkills: vi.fn(),
  useCreateTask: vi.fn(),
  useUpdateTask: vi.fn(),
  useDeleteTask: vi.fn(),
}));

function mockBase() {
  vi.mocked(useSkills).mockReturnValue({
    data: [
      {
        name: "firecrawl",
        description: "Web tools",
        configured: true,
        secrets: [],
      },
    ],
    isLoading: false,
    isError: false,
    error: null,
  } as never);
  vi.mocked(useCreateTask).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
    reset: vi.fn(),
  } as never);
  vi.mocked(useUpdateTask).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
    reset: vi.fn(),
  } as never);
  vi.mocked(useDeleteTask).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
}

describe("TasksPage", () => {
  it("lists tasks and deletes one", () => {
    const remove = vi.fn();
    mockBase();
    vi.mocked(useDeleteTask).mockReturnValue({
      mutate: remove,
      isPending: false,
      error: null,
    } as never);
    vi.mocked(useTasks).mockReturnValue({
      data: {
        items: [
          {
            id: "task-1",
            name: "Tender analysis",
            description: "Summarize a tender",
            instructions: "Analyze the tender below.",
            skills: ["firecrawl"],
            createdAt: new Date().toISOString(),
            updatedAt: new Date().toISOString(),
          },
        ],
      },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.spyOn(window, "confirm").mockReturnValue(true);

    render(<TasksPage />);

    expect(screen.getByText("Tender analysis")).toBeInTheDocument();
    expect(screen.getByText("firecrawl")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(remove).toHaveBeenCalledWith("task-1");
  });

  it("prefills a starter template into the create form", () => {
    mockBase();
    vi.mocked(useTasks).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);

    render(<TasksPage />);

    expect(screen.getByText("No tasks yet")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Generate a report").closest("button")!);
    expect(screen.getByDisplayValue("Generate a report")).toBeInTheDocument();
    expect(
      screen.getByDisplayValue(/Create a well-researched report/),
    ).toBeInTheDocument();
  });
});
