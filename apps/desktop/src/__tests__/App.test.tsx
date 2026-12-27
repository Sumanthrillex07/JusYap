import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../App";

describe("JusYap Phase 0 Shell", () => {
  it("renders honest foundation status and tagline", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: /JusYap/i })).toBeInTheDocument();
    expect(screen.getByText(/Speak naturally\. Write effortlessly\./i)).toBeInTheDocument();
    expect(screen.getByText(/Toolchain Needed/i)).toBeInTheDocument();
    expect(screen.getByText(/IPC Protocol v1\.0\.0/i)).toBeInTheDocument();
  });

  it("switches between Light, Dark, and System themes", () => {
    render(<App />);
    const darkBtn = screen.getByRole("button", { name: "Dark" });
    const lightBtn = screen.getByRole("button", { name: "Light" });

    fireEvent.click(darkBtn);
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(darkBtn).toHaveAttribute("aria-pressed", "true");

    fireEvent.click(lightBtn);
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    expect(lightBtn).toHaveAttribute("aria-pressed", "true");
  });
});
