import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { SettingsPage } from "../pages/SettingsPage";
import {
  useProvider,
  useProviderModels,
  useSaveProvider,
  useSaveSkillSecrets,
  useSaveTelegram,
  useSkills,
  useTelegramSettings,
  useTestProvider,
  useTestTelegram,
} from "../hooks";

vi.mock("../hooks", () => ({
  useProvider: vi.fn(),
  useProviderModels: vi.fn(),
  useSaveProvider: vi.fn(),
  useTestProvider: vi.fn(),
  useSkills: vi.fn(),
  useSaveSkillSecrets: vi.fn(),
  useTelegramSettings: vi.fn(),
  useSaveTelegram: vi.fn(),
  useTestTelegram: vi.fn(),
}));

describe("SettingsPage", () => {
  beforeEach(() => {
    vi.mocked(useProviderModels).mockReturnValue({
      data: { items: [] },
      isLoading: false,
      isError: false,
      isFetching: false,
      refetch: vi.fn(),
    } as never);
    vi.mocked(useTelegramSettings).mockReturnValue({
      data: {
        chatId: "",
        hasBotToken: false,
        botTokenHint: null,
        configured: false,
        updatedAt: null,
      },
      isLoading: false,
    } as never);
    vi.mocked(useSaveTelegram).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useTestTelegram).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
  });

  it("prefills the TrustedTokens endpoint", () => {
    vi.mocked(useProvider).mockReturnValue({
      data: {
        baseUrl: null,
        model: null,
        hasApiKey: false,
        apiKeyHint: null,
        updatedAt: null,
        configured: false,
      },
      isLoading: false,
    } as never);
    vi.mocked(useSaveProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);
    vi.mocked(useTestProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useSkills).mockReturnValue({
      data: [
        {
          name: "firecrawl",
          description: "Web tools",
          configured: false,
          secrets: [
            {
              name: "FIRECRAWL_API_KEY",
              label: "Firecrawl API key",
              required: true,
              configured: false,
              hint: null,
            },
          ],
        },
      ],
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useSaveSkillSecrets).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);

    render(<SettingsPage />);

    expect(screen.getByDisplayValue("https://api.trustedtokens.eu/v1")).toBeInTheDocument();
    expect(screen.getAllByText(/encrypted at rest/).length).toBeGreaterThan(0);
    expect(screen.getByText("Firecrawl API key")).toBeInTheDocument();
  });

  it("saves a Firecrawl key without echoing it", async () => {
    const saveSecrets = vi.fn().mockResolvedValue({});
    vi.mocked(useProvider).mockReturnValue({
      data: null,
      isLoading: false,
    } as never);
    vi.mocked(useSaveProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useTestProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useSkills).mockReturnValue({
      data: [
        {
          name: "firecrawl",
          description: "Web tools",
          configured: false,
          secrets: [
            {
              name: "FIRECRAWL_API_KEY",
              label: "Firecrawl API key",
              required: true,
              configured: false,
              hint: null,
            },
          ],
        },
      ],
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useSaveSkillSecrets).mockReturnValue({
      mutateAsync: saveSecrets,
      isPending: false,
      error: null,
    } as never);

    render(<SettingsPage />);
    fireEvent.change(screen.getByLabelText("Firecrawl API key"), {
      target: { value: "fc-1234567890" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: "Save firecrawl credential" }),
    );

    expect(saveSecrets).toHaveBeenCalledWith({
      secrets: { FIRECRAWL_API_KEY: "fc-1234567890" },
    });
  });

  it("toggles a stored key without deleting it", async () => {
    const saveSecrets = vi.fn().mockResolvedValue({});
    vi.mocked(useProvider).mockReturnValue({
      data: null,
      isLoading: false,
    } as never);
    vi.mocked(useSaveProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useTestProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useSkills).mockReturnValue({
      data: [
        {
          name: "firecrawl",
          description: "Web tools",
          configured: true,
          useKey: true,
          secrets: [
            {
              name: "FIRECRAWL_API_KEY",
              label: "Firecrawl API key",
              required: false,
              configured: true,
              enabled: true,
              hint: "fc-1…7890",
            },
          ],
        },
      ],
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useSaveSkillSecrets).mockReturnValue({
      mutateAsync: saveSecrets,
      isPending: false,
      error: null,
    } as never);

    render(<SettingsPage />);
    fireEvent.click(screen.getByRole("switch", { name: "Use stored key" }));

    expect(saveSecrets).toHaveBeenCalledWith({ useKey: false });
  });

  it("does not offer keyless mode for a required-only skill", () => {
    vi.mocked(useProvider).mockReturnValue({
      data: null,
      isLoading: false,
    } as never);
    vi.mocked(useSaveProvider).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
      reset: vi.fn(),
    } as never);
    vi.mocked(useTestProvider).mockReturnValue({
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
          configured: true,
          useKey: true,
          secrets: [
            {
              name: "ELEVENLABS_API_KEY",
              label: "ElevenLabs API key",
              required: true,
              configured: true,
              enabled: true,
              hint: "sk-1…7890",
            },
          ],
        },
      ],
      isLoading: false,
      isError: false,
      error: null,
    } as never);
    vi.mocked(useSaveSkillSecrets).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);

    render(<SettingsPage />);

    expect(screen.getByText("ElevenLabs API key")).toBeInTheDocument();
    expect(
      screen.queryByRole("switch", { name: "Use stored key" }),
    ).not.toBeInTheDocument();
  });
});
