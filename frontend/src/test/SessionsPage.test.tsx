import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { SessionsPage } from "../pages/SessionsPage";
import { api } from "../api";
import {
  useCreateSession,
  useCreateTurn,
  useSessions,
  useSkills,
  useTasks,
} from "../hooks";

vi.mock("../hooks", () => ({
  useSessions: vi.fn(),
  useCreateSession: vi.fn(),
  useCreateTurn: vi.fn(),
  useSkills: vi.fn(),
  useTasks: vi.fn(),
}));

function mockSkills() {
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
  vi.mocked(useTasks).mockReturnValue({
    data: { items: [] },
    isLoading: false,
    isError: false,
    error: null,
  } as never);
}

describe("SessionsPage", () => {
  it("lists sessions and starts a new one with a first message", async () => {
    const createSession = vi.fn().mockResolvedValue({ id: "session-1" });
    const createTurn = vi.fn().mockResolvedValue({ id: "run-1" });
    vi.mocked(useSessions).mockReturnValue({
      data: {
        items: [
          {
            id: "session-1",
            title: "My session",
            turnCount: 2,
            lastActivity: new Date().toISOString(),
            hasActiveTurn: false,
            latestTurnId: "turn-2",
            latestTurnStatus: "succeeded",
            skills: [],
            createdAt: new Date().toISOString(),
            updatedAt: new Date().toISOString(),
          },
        ],
      },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: createSession,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: createTurn,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    mockSkills();

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    expect(screen.getByText("My session")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "  Research RBTX and build a brief  " } },
    );
    fireEvent.click(
      screen.getByRole("checkbox", { name: "Toggle firecrawl skill" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Start session" }));

    expect(createSession).toHaveBeenCalledWith({
      skills: ["firecrawl"],
      taskId: undefined,
    });
    await waitFor(() => {
      expect(createTurn).toHaveBeenCalledWith({
        prompt: "Research RBTX and build a brief",
        sessionId: "session-1",
      });
    });
  });

  it("disables the start button until a message is entered", () => {
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    mockSkills();

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    const start = screen.getByRole("button", { name: "Start session" });
    expect(start).toBeDisabled();
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "Do something" } },
    );
    expect(start).toBeEnabled();
  });

  it("offers the created session when the first turn fails", async () => {
    const createSession = vi.fn().mockResolvedValue({ id: "session-9" });
    const createTurn = vi.fn().mockRejectedValue(new Error("provider missing"));
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: createSession,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: createTurn,
      isPending: false,
      error: new Error("provider missing"),
      reset: vi.fn(),
    } as never);
    mockSkills();

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "Do something" } },
    );
    fireEvent.click(screen.getByRole("button", { name: "Start session" }));

    expect(
      await screen.findByText(/Session created, but the first turn could not be queued/),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("link", { name: "Open the session without the message" }),
    ).toHaveAttribute("href", "/sessions/session-9");
  });

  it("shows an empty state", () => {
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    mockSkills();

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    expect(screen.getByText("No sessions yet")).toBeInTheDocument();
  });

  it("pre-selects a task's skills and sends the task id", async () => {
    const createSession = vi.fn().mockResolvedValue({ id: "session-3" });
    const createTurn = vi.fn().mockResolvedValue({ id: "run-3" });
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: createSession,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: createTurn,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    mockSkills();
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

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "Tender 42 details" } },
    );
    fireEvent.change(screen.getByRole("combobox"), {
      target: { value: "task-1" },
    });

    expect(
      screen.getByRole("checkbox", { name: "Toggle firecrawl skill" }),
    ).toBeChecked();
    fireEvent.click(screen.getByRole("button", { name: "Start session" }));

    await waitFor(() => {
      expect(createSession).toHaveBeenCalledWith({
        skills: ["firecrawl"],
        taskId: "task-1",
      });
    });
  });

  it("uploads attachments before sending the first turn", async () => {
    const createSession = vi.fn().mockResolvedValue({ id: "session-7" });
    const createTurn = vi.fn().mockResolvedValue({ id: "run-7" });
    const upload = vi.spyOn(api, "uploadSessionFile").mockResolvedValue({
      name: "brief.txt",
      sizeBytes: 5,
      modifiedAt: "",
    });
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: createSession,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: createTurn,
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    mockSkills();

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "Summarize the brief" } },
    );
    const fileInput = document.querySelector(
      'input[type="file"]',
    ) as HTMLInputElement;
    const file = new File(["hello"], "brief.txt", { type: "text/plain" });
    fireEvent.change(fileInput, { target: { files: [file] } });
    expect(screen.getByText("brief.txt")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Start session" }));

    await waitFor(() => {
      expect(upload).toHaveBeenCalledWith("session-7", file);
    });
    await waitFor(() => {
      expect(createTurn).toHaveBeenCalledWith({
        prompt: "Summarize the brief",
        sessionId: "session-7",
      });
    });
    upload.mockRestore();
  });

  it("blocks starting a session that selects an unconfigured key", () => {
    vi.mocked(useSessions).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useCreateSession).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useCreateTurn).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useSkills).mockReturnValue({
      data: [
        {
          name: "elevenlabs",
          description: "Voice and audio",
          configured: false,
          useKey: false,
          secrets: [
            {
              name: "ELEVENLABS_API_KEY",
              label: "ElevenLabs API key",
              required: true,
              configured: false,
              enabled: false,
              hint: null,
            },
          ],
        },
      ],
      isLoading: false,
      isError: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <SessionsPage />
      </MemoryRouter>,
    );

    fireEvent.click(screen.getByRole("button", { name: "New session" }));
    fireEvent.change(
      screen.getByPlaceholderText(/Research igus' RBTX platform/),
      { target: { value: "Make a voiceover for the launch page" } },
    );
    const start = screen.getByRole("button", { name: "Start session" });
    expect(start).toBeEnabled();

    fireEvent.click(
      screen.getByRole("checkbox", { name: "Toggle elevenlabs skill" }),
    );

    expect(start).toBeDisabled();
    expect(screen.getByText(/needs an API key/)).toBeInTheDocument();
  });
});
