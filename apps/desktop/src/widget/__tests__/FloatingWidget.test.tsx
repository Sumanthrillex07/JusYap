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
    const onStop = vi.fn();
    const onCancel = vi.fn();
    const { rerender } = render(
      <FloatingWidget
        state="recording"
        writingMode="developer"
        elapsedMs={12_000}
        levels={[0, 0.5, ...Array(6).fill(0)]}
        onStop={onStop}
        onCancel={onCancel}
      />,
    );
    expect(screen.getByText("0:12")).toBeInTheDocument();
    // Mode badge hides while Stop/Cancel are shown so pills never crowd or overlap.
    expect(screen.queryByText("developer")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop recording" }));
    expect(onStop).toHaveBeenCalledTimes(1);

    const silentBar = screen.getByTestId("wave-sample-0");
    const loudBar = screen.getByTestId("wave-sample-1");
    expect(silentBar.style.height).toBe("14%"); // flat rest when RMS is 0
    expect(parseInt(loudBar.style.height, 10)).toBeGreaterThan(50);

    // Live transcript renders on its own truncated row without clipping controls.
    rerender(
      <FloatingWidget
        state="recording_live"
        writingMode="casual"
        elapsedMs={3_000}
        levels={Array(18).fill(0.4)}
        waveformStyle="dots"
        liveTranscript="Hello, how are you?"
        onStop={onStop}
        onCancel={onCancel}
      />,
    );
    expect(screen.getByText("0:03")).toBeInTheDocument();
    expect(screen.getByText("Hello, how are you?")).toBeInTheDocument();
    expect(screen.queryByText("casual")).not.toBeInTheDocument();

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
      expect(screen.getByText("smart")).toBeInTheDocument();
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
