import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { NewRunForm } from "../components/NewRunForm";
import { useCreateRun, useProvider } from "../hooks";

vi.mock("../hooks", () => ({
  useProvider: vi.fn(),
  useCreateRun: vi.fn(),
}));

describe("NewRunForm", () => {
  it("guides the user to settings when the provider is missing", () => {
    vi.mocked(useProvider).mockReturnValue({
      data: { configured: false, model: null },
      isLoading: false,
    } as never);
    vi.mocked(useCreateRun).mockReturnValue({
      mutateAsync: vi.fn(),
      isPending: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <NewRunForm />
      </MemoryRouter>,
    );

    expect(screen.getByText(/Configure a provider/)).toBeInTheDocument();
  });

  it("submits a prompt when configured", async () => {
    const mutateAsync = vi.fn().mockResolvedValue({ id: "run-1" });
    vi.mocked(useProvider).mockReturnValue({
      data: { configured: true, model: "test-model" },
      isLoading: false,
    } as never);
    vi.mocked(useCreateRun).mockReturnValue({
      mutateAsync,
      isPending: false,
      error: null,
    } as never);

    render(
      <MemoryRouter>
        <NewRunForm />
      </MemoryRouter>,
    );

    fireEvent.change(screen.getByPlaceholderText(/Describe what the agent/), {
      target: { value: "Write a short poem" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Start run" }));

    await waitFor(() =>
      expect(mutateAsync).toHaveBeenCalledWith({
        prompt: "Write a short poem",
        model: undefined,
      }),
    );
  });
});
