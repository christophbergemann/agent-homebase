import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { SettingsPage } from "../pages/SettingsPage";
import { useProvider, useSaveProvider, useTestProvider } from "../hooks";

vi.mock("../hooks", () => ({
  useProvider: vi.fn(),
  useSaveProvider: vi.fn(),
  useTestProvider: vi.fn(),
}));

describe("SettingsPage", () => {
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

    render(<SettingsPage />);

    expect(screen.getByDisplayValue("https://api.trustedtokens.eu/v1")).toBeInTheDocument();
    expect(screen.getByText(/encrypted at rest/)).toBeInTheDocument();
  });
});
