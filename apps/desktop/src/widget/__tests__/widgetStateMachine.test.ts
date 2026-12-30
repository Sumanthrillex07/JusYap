import { describe, expect, it } from "vitest";
import { createInitialWidgetState, reduceWidgetState } from "../widgetStateMachine";

describe("widgetStateMachine", () => {
  it("runs complete recording -> transcribing -> enhancing -> inserting -> inserted flow", () => {
    let s = createInitialWidgetState(8);

    let step = reduceWidgetState(
      s,
      { type: "ipc", event: "recording.started", operationId: "op-1", payload: { writing_mode: "developer" } },
      8,
    );
    s = step.next;
    expect(s.state).toBe("recording");
    expect(s.writingMode).toBe("developer");
    expect(s.activeOpId).toBe("op-1");
    expect(step.clearTimers).toBe(true);

    s = reduceWidgetState(
      s,
      { type: "ipc", event: "audio.level", operationId: "op-1", payload: { rms: 0.4, elapsed_ms: 1200 } },
      8,
    ).next;
    expect(s.elapsedMs).toBe(1200);
    expect(s.levels[7]).toBe(0.4);

    step = reduceWidgetState(s, { type: "ipc", event: "recording.stopped", operationId: "op-1" }, 8);
    expect(step.next.state).toBe("processing");
    expect(step.armWatchdog).toBe(true);
    s = step.next;

    s = reduceWidgetState(
      s,
      { type: "ipc", event: "transcription.completed", operationId: "op-1", payload: { transcript: "ship it" } },
      8,
    ).next;
    expect(s.state).toBe("enhancing");

    s = reduceWidgetState(s, { type: "ipc", event: "insertion.request", operationId: "op-1" }, 8).next;
    expect(s.state).toBe("inserting");

    step = reduceWidgetState(
      s,
      { type: "insertion_result", operationId: "op-1", payload: { ok: true, strategy: "clipboard_paste" } },
      8,
    );
    expect(step.next.state).toBe("success");
    expect(step.next.successMessage).toBeUndefined();
    expect(step.scheduleHideMs).toBe(1500);
  });

  it("ignores stale events from an older operation", () => {
    let s = reduceWidgetState(
      createInitialWidgetState(8),
      { type: "ipc", event: "recording.started", operationId: "op-2", payload: { writing_mode: "casual" } },
      8,
    ).next;

    // Stale cancel & error from op-1 MUST be dropped.
    expect(
      reduceWidgetState(s, { type: "ipc", event: "operation.cancelled", operationId: "op-1" }, 8).next,
    ).toBe(s);
    expect(
      reduceWidgetState(s, { type: "ipc", event: "engine.error", operationId: "op-1", payload: { message: "old" } }, 8)
        .next,
    ).toBe(s);
    expect(
      reduceWidgetState(s, { type: "insertion_result", operationId: "op-1", payload: { ok: false, error: "old" } }, 8)
        .next,
    ).toBe(s);
  });

  it("shows honest clipboard fallback message instead of Inserted", () => {
    const active = reduceWidgetState(
      createInitialWidgetState(8),
      { type: "ipc", event: "recording.started", operationId: "op-3", payload: {} },
      8,
    ).next;
    const step = reduceWidgetState(
      active,
      {
        type: "insertion_result",
        operationId: "op-3",
        payload: { ok: true, strategy: "clipboard_only", message: "Copied (Admin app) · Ctrl+V" },
      },
      8,
    );
    expect(step.next.state).toBe("success");
    expect(step.next.successMessage).toBe("Copied (Admin app) · Ctrl+V");
    expect(step.scheduleHideMs).toBe(2600);
  });

  it("handles empty transcript and timeout safely without overwriting success", () => {
    const active = reduceWidgetState(
      createInitialWidgetState(8),
      { type: "ipc", event: "recording.started", operationId: "op-4", payload: {} },
      8,
    ).next;
    const emptyStep = reduceWidgetState(
      active,
      { type: "ipc", event: "transcription.completed", operationId: "op-4", payload: { transcript: "   " } },
      8,
    );
    expect(emptyStep.next.state).toBe("error");
    expect(emptyStep.next.errorMessage).toBe("No speech detected");
    expect(emptyStep.scheduleHideMs).toBe(1500);

    const successState = reduceWidgetState(
      active,
      { type: "insertion_result", operationId: "op-4", payload: { ok: true, strategy: "clipboard_paste" } },
      8,
    ).next;
    expect(reduceWidgetState(successState, { type: "timeout" }, 8).next).toBe(successState);
  });

  it("auto-dismisses Ready to copy and insertion failures, and handles Copy and Dismiss cleanly", () => {
    const active = reduceWidgetState(
      createInitialWidgetState(8),
      { type: "ipc", event: "recording.started", operationId: "op-5", payload: { writing_mode: "smart" } },
      8,
    ).next;

    const previewStep = reduceWidgetState(
      active,
      { type: "insertion_preview", operationId: "op-5", payload: { text: "Draft note" } },
      8,
    );
    expect(previewStep.next.state).toBe("error");
    expect(previewStep.next.isPreview).toBe(true);
    expect(previewStep.next.errorMessage).toBe("Ready to copy");
    expect(previewStep.next.preservedText).toBe("Draft note");
    expect(previewStep.scheduleHideMs).toBe(12_000);

    const copiedStep = reduceWidgetState(previewStep.next, { type: "copied" }, 8);
    expect(copiedStep.next.state).toBe("success");
    expect(copiedStep.next.successMessage).toBe("Copied");
    expect(copiedStep.next.preservedText).toBeUndefined();
    expect(copiedStep.scheduleHideMs).toBe(950);

    const failStep = reduceWidgetState(
      active,
      { type: "insertion_result", operationId: "op-5", payload: { ok: false, error: "Blocked", text: "Keep me" } },
      8,
    );
    expect(failStep.next.isPreview).toBe(false);
    expect(failStep.scheduleHideMs).toBe(12_000);

    const dismissStep = reduceWidgetState(failStep.next, { type: "dismiss" }, 8);
    expect(dismissStep.next.state).toBe("hidden");
    expect(dismissStep.next.activeOpId).toBeNull();
    expect(dismissStep.next.preservedText).toBeUndefined();
    expect(dismissStep.clearTimers).toBe(true);
  });

  it("streams live partial transcripts into recording_live and clears on dismiss", () => {
    let s = reduceWidgetState(
      createInitialWidgetState(8),
      { type: "ipc", event: "recording.started", operationId: "op-6", payload: { writing_mode: "smart" } },
      8,
    ).next;

    const live = reduceWidgetState(
      s,
      {
        type: "ipc",
        event: "transcription.progress",
        operationId: "op-6",
        payload: { is_live: true, partial_text: "hello from tinyasr" },
      },
      8,
    );
    expect(live.next.state).toBe("recording_live");
    expect(live.next.liveTranscript).toBe("hello from tinyasr");
    expect(live.armWatchdog).toBeUndefined();

    const dismissed = reduceWidgetState(live.next, { type: "dismiss" }, 8);
    expect(dismissed.next.liveTranscript).toBeUndefined();
  });
});
