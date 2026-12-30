import type { WidgetState, WritingMode } from "@shared/contracts/ipc";

export interface WidgetViewState {
  state: WidgetState;
  writingMode: WritingMode;
  activeOpId: string | null;
  elapsedMs: number;
  levels: number[];
  progress: number;
  liveTranscript?: string;
  successMessage?: string;
  errorMessage?: string;
  preservedText?: string;
  isPreview?: boolean;
}

export interface WidgetAction {
  type: "ipc" | "insertion_result" | "insertion_preview" | "timeout" | "dismiss" | "copied";
  event?: string;
  operationId?: string;
  payload?: Record<string, unknown>;
}

export interface WidgetTransition {
  next: WidgetViewState;
  scheduleHideMs?: number;
  clearTimers?: boolean;
  armWatchdog?: boolean;
}

const VALID_MODES = new Set<WritingMode>([
  "standard",
  "smart",
  "professional",
  "developer",
  "casual",
]);

export function createInitialWidgetState(barCount: number): WidgetViewState {
  return {
    state: "hidden",
    writingMode: "smart",
    activeOpId: null,
    elapsedMs: 0,
    levels: Array.from({ length: barCount }, () => 0),
    progress: 0,
  };
}

/**
 * Pure, race-safe reducer for the floating desktop widget.
 * Ignores stale events belonging to an older operation so rapid start/stop/cancel
 * sequences can never leave the widget invisible, stuck, or showing wrong output.
 */
export function reduceWidgetState(
  current: WidgetViewState,
  action: WidgetAction,
  barCount: number,
): WidgetTransition {
  const emptyLevels = () => Array.from({ length: barCount }, () => 0);

  if (action.type === "dismiss") {
    return {
      next: {
        ...current,
        activeOpId: null,
        state: "hidden",
        levels: emptyLevels(),
        liveTranscript: undefined,
        successMessage: undefined,
        errorMessage: undefined,
        preservedText: undefined,
        isPreview: false,
      },
      clearTimers: true,
    };
  }

  if (action.type === "copied") {
    return {
      next: {
        ...current,
        activeOpId: null,
        state: "success",
        successMessage: "Copied",
        errorMessage: undefined,
        preservedText: undefined,
        isPreview: false,
      },
      clearTimers: true,
      scheduleHideMs: 950,
    };
  }

  if (action.type === "timeout") {
    if (
      current.state === "hidden" ||
      current.state === "success" ||
      current.state === "cancelled" ||
      current.state === "error"
    ) {
      return { next: current };
    }
    return {
      next: {
        ...current,
        activeOpId: null,
        errorMessage: "Request timed out",
        isPreview: false,
        state: "error",
      },
      clearTimers: true,
      scheduleHideMs: 2500,
    };
  }

  const payload = action.payload ?? {};
  const evOpId = action.operationId ?? (typeof payload.operation_id === "string" ? payload.operation_id : undefined);

  if (action.type === "insertion_result") {
    if (evOpId && current.activeOpId && evOpId !== current.activeOpId) {
      return { next: current };
    }
    const ok = Boolean(payload.ok);
    if (ok) {
      const isClipboardFallback = payload.strategy === "clipboard_only";
      const msg =
        typeof payload.message === "string" && payload.message
          ? payload.message
          : isClipboardFallback
            ? "Copied · press Ctrl+V"
            : undefined;
      return {
        next: {
          ...current,
          activeOpId: null,
          successMessage: msg,
          errorMessage: undefined,
          preservedText: undefined,
          isPreview: false,
          state: "success",
        },
        clearTimers: true,
        scheduleHideMs: isClipboardFallback ? 2600 : 1500,
      };
    }
    return {
      next: {
        ...current,
        activeOpId: null,
        successMessage: undefined,
        errorMessage:
          typeof payload.error === "string" && payload.error
            ? payload.error
            : "Insertion failed",
        preservedText: typeof payload.text === "string" ? payload.text : undefined,
        isPreview: false,
        state: "error",
      },
      clearTimers: true,
      // Never strand the pill forever on screen — transcript is saved in Recent (Ctrl+Alt+V).
      scheduleHideMs: 12_000,
    };
  }

  if (action.type === "insertion_preview") {
    if (evOpId && current.activeOpId && evOpId !== current.activeOpId) {
      return { next: current };
    }
    return {
      next: {
        ...current,
        activeOpId: null,
        successMessage: undefined,
        errorMessage: "Ready to copy",
        preservedText: typeof payload.text === "string" ? payload.text : undefined,
        isPreview: true,
        state: "error",
      },
      clearTimers: true,
      // Auto-dismiss after 12s if ignored so the pill never stays stuck at the bottom.
      scheduleHideMs: 12_000,
    };
  }

  const ev = action.event;
  if (ev === "recording.started") {
    const modeCandidate = payload.writing_mode;
    const nextMode =
      typeof modeCandidate === "string" && VALID_MODES.has(modeCandidate as WritingMode)
        ? (modeCandidate as WritingMode)
        : current.writingMode;
    return {
      next: {
        ...current,
        state: "recording",
        writingMode: nextMode,
        activeOpId: evOpId ?? null,
        elapsedMs: 0,
        levels: emptyLevels(),
        progress: 0,
        liveTranscript: undefined,
        successMessage: undefined,
        errorMessage: undefined,
        preservedText: undefined,
        isPreview: false,
      },
      clearTimers: true,
    };
  }

  // Drop stale events for any operation other than the currently active one.
  if (evOpId && current.activeOpId && evOpId !== current.activeOpId) {
    return { next: current };
  }

  if (ev === "audio.level") {
    if (current.state !== "recording" && current.state !== "recording_live") {
      return { next: current };
    }
    const rms = Number(payload.rms ?? 0);
    const ms = Number(payload.elapsed_ms ?? current.elapsedMs);
    const nextLevels = [...current.levels.slice(1), Number.isFinite(rms) ? rms : 0];
    return {
      next: {
        ...current,
        elapsedMs: Number.isFinite(ms) ? ms : current.elapsedMs,
        levels: nextLevels,
      },
    };
  }

  if (ev === "recording.stopped") {
    return {
      next: { ...current, progress: 0, state: "processing" },
      armWatchdog: true,
    };
  }

  if (ev === "transcription.progress") {
    const isLive = Boolean(payload.is_live);
    const partial = typeof payload.partial_text === "string" ? payload.partial_text : undefined;
    if (isLive && partial !== undefined) {
      return {
        next: {
          ...current,
          liveTranscript: partial,
          state: "recording_live",
        },
      };
    }
    return {
      next: {
        ...current,
        progress: Number(payload.percent ?? 0),
        state: "processing",
      },
      armWatchdog: true,
    };
  }

  if (ev === "transcription.completed") {
    const text = String(payload.transcript ?? "").trim();
    if (!text) {
      return {
        next: {
          ...current,
          activeOpId: null,
          errorMessage: "No speech detected",
          isPreview: false,
          state: "error",
        },
        clearTimers: true,
        scheduleHideMs: 1500,
      };
    }
    return {
      next: { ...current, progress: 100, state: "enhancing" },
      armWatchdog: true,
    };
  }

  if (ev === "enhancement.started") {
    return {
      next: { ...current, state: "enhancing" },
      armWatchdog: true,
    };
  }

  if (ev === "insertion.request") {
    return {
      next: { ...current, state: "inserting" },
      armWatchdog: true,
    };
  }

  if (ev === "operation.cancelled") {
    return {
      next: {
        ...current,
        activeOpId: null,
        levels: emptyLevels(),
        isPreview: false,
        state: "cancelled",
      },
      clearTimers: true,
      scheduleHideMs: 900,
    };
  }

  if (ev === "engine.error") {
    return {
      next: {
        ...current,
        activeOpId: null,
        errorMessage: String(payload.message ?? "Engine error"),
        isPreview: false,
        state: "error",
      },
      clearTimers: true,
      scheduleHideMs: 3500,
    };
  }

  return { next: current };
}
