import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { FloatingWidget } from "../FloatingWidget";

const zeroLevels = Array.from({ length: 8 }, () => 0);

describe("FloatingWidget", () => {
  it("renders nothing when hidden", () => {
    const { container } = render(
      <FloatingWidget state="hidden" writingMode="smart" elapsedMs={0} levels={zeroLevels} />,
    );
    expect(container.firstChild).toBeNull();
  });

  it("renders distinct states and drives waveform strictly from real levels", () => {
    const { rerender } = render(
      <FloatingWidget
        state="recording"
        writingMode="developer"
        elapsedMs={12_000}
        levels={[0, 0.5, ...Array(6).fill(0)]}
      />,
    );
    expect(screen.getByText("0:12")).toBeInTheDocument();
    expect(screen.getByText("developer")).toBeInTheDocument();

    const silentBar = screen.getByTestId("wave-sample-0");
    const loudBar = screen.getByTestId("wave-sample-1");
    expect(silentBar.style.height).toBe("14%"); // flat rest when RMS is 0
    expect(parseInt(loudBar.style.height, 10)).toBeGreaterThan(50);

    for (const [st, expected] of [
      ["appearing", /Ready/i],
      ["processing", /Transcribing/i],
      ["enhancing", /Refining/i],
      ["inserting", /Inserting/i],
      ["success", /Inserted/i],
      ["cancelled", /Cancelled/i],
    ] as const) {
      rerender(
        <FloatingWidget state={st} writingMode="smart" elapsedMs={0} levels={zeroLevels} />,
      );
      expect(screen.getByText(expected)).toBeInTheDocument();
    }
  });

  it("preserves text, offers Copy + Dismiss, hides mode badge to avoid overflow, and avoids container opacity", () => {
    const onCopy = vi.fn();
    const onDismiss = vi.fn();
    render(
      <FloatingWidget
        state="error"
        writingMode="professional"
        elapsedMs={0}
        levels={zeroLevels}
        errorMessage="Ready to copy"
        preservedText="Important dictated note"
        isPreview
        transparency={0.96}
        onCopyPreserved={onCopy}
        onDismiss={onDismiss}
      />,
    );
    expect(screen.getByText("Ready to copy")).toBeInTheDocument();
    // Mode badge hides when Copy + Dismiss are displayed so compact 280px pills never overflow.
    expect(screen.queryByText("professional")).not.toBeInTheDocument();
    // Container must NOT set CSS opacity (prevents WebView2 GPU flicker/washed-out text on laptops).
    const card = screen.getByRole("status");
    expect(card.style.opacity).toBe("");

    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(onCopy).toHaveBeenCalledWith("Important dictated note");
    fireEvent.click(screen.getByRole("button", { name: "Dismiss notification" }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });
});
