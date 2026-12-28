import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Onboarding } from "../Onboarding";

describe("Onboarding", () => {
  it("walks forward and backward through all 10 steps and finishes", () => {
    const onComplete = vi.fn();
    render(<Onboarding onComplete={onComplete} onCancel={vi.fn()} />);

    expect(screen.getByText("Welcome to jusyap")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Back" })).toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(screen.getByText("Language configuration")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByText("Welcome to jusyap")).toBeInTheDocument();

    for (let i = 0; i < 9; i++) {
      fireEvent.click(screen.getByRole("button", { name: "Next" }));
    }
    expect(screen.getByText("You're ready")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Finish Setup" }));
    expect(onComplete).toHaveBeenCalledTimes(1);
  });
});
