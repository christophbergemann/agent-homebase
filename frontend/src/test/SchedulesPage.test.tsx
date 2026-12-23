import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { SchedulesPage } from "../pages/SchedulesPage";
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

vi.mock("../hooks", () => ({
  useSchedules: vi.fn(),
  useSkills: vi.fn(),
  useTelegramSettings: vi.fn(),
  useCreateSchedule: vi.fn(),
  useUpdateSchedule: vi.fn(),
  useUpdateScheduleById: vi.fn(),
  useDeleteSchedule: vi.fn(),
  useRunSchedule: vi.fn(),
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
  vi.mocked(useTelegramSettings).mockReturnValue({
    data: { chatId: "42", configured: true },
    isLoading: false,
  } as never);
  vi.mocked(useCreateSchedule).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
    reset: vi.fn(),
  } as never);
  vi.mocked(useUpdateSchedule).mockReturnValue({
    mutateAsync: vi.fn(),
    isPending: false,
    error: null,
    reset: vi.fn(),
  } as never);
  vi.mocked(useUpdateScheduleById).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useDeleteSchedule).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
  vi.mocked(useRunSchedule).mockReturnValue({
    mutate: vi.fn(),
    isPending: false,
    error: null,
  } as never);
}

function schedule(overrides: Record<string, unknown> = {}) {
  return {
    id: "sched-1",
    name: "Daily tender check",
    prompt: "Check the tender portal and update the report.",
    skills: ["firecrawl"],
    scheduleKind: "daily",
    intervalMinutes: null,
    atTime: "09:30",
    enabled: true,
    telegramMode: "always",
    telegramFocus: "",
    sessionId: "session-1",
    nextRunAt: "2026-12-07T08:30:00Z",
    lastRunAt: null,
    lastStatus: "queued",
    lastError: null,
    createdAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    ...overrides,
  };
}

describe("SchedulesPage", () => {
  it("lists schedules and toggles one", () => {
    const toggle = vi.fn();
    mockBase();
    vi.mocked(useUpdateScheduleById).mockReturnValue({
      mutate: toggle,
      isPending: false,
      error: null,
    } as never);
    vi.mocked(useSchedules).mockReturnValue({
      data: { items: [schedule()] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <SchedulesPage />
      </MemoryRouter>,
    );

    expect(screen.getByText("Daily tender check")).toBeInTheDocument();
    expect(screen.getByText(/Daily at 09:30/)).toBeInTheDocument();
    expect(screen.getByText(/Telegram every run/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("switch", { name: "Enable Daily tender check" }));
    expect(toggle).toHaveBeenCalledWith({
      id: "sched-1",
      schedule: expect.objectContaining({ enabled: false }),
    });
  });

  it("creates an interval schedule from the dialog", async () => {
    const create = vi.fn().mockResolvedValue({});
    mockBase();
    vi.mocked(useCreateSchedule).mockReturnValue({
      mutateAsync: create,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useSchedules).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <SchedulesPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New schedule" }));
    fireEvent.change(screen.getByPlaceholderText(/Daily market report/), {
      target: { value: "Hourly check" },
    });
    fireEvent.change(
      screen.getByPlaceholderText(/What should the agent do on each run/),
      { target: { value: "Check the portal." } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Create schedule" }));

    expect(create).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Hourly check",
        prompt: "Check the portal.",
        scheduleKind: "interval",
        intervalMinutes: 60,
        enabled: true,
      }),
    );
  });
});
