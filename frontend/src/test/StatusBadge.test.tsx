import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { StatusBadge } from "../components/StatusBadge";

describe("StatusBadge", () => {
  it("renders the status label", () => {
    render(<StatusBadge status="running" />);
    expect(screen.getByText("running")).toBeInTheDocument();
  });

  it("styles terminal states", () => {
    const { container } = render(<StatusBadge status="failed" />);
    expect(container.firstChild).toHaveClass("text-rose-300");
  });
});
