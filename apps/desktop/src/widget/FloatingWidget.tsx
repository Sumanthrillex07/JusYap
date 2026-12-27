import type { AnimationLevel, WidgetState, WritingMode } from "@shared/contracts/ipc";
import { RealWaveform } from "./RealWaveform";

export interface FloatingWidgetProps {
  state: WidgetState;
  writingMode: WritingMode;
  elapsedMs: number;
  levels: readonly number[];
  progressPercent?: number;
  liveTranscript?: string;
  successMessage?: string;
  errorMessage?: string;
  preservedText?: string;
  transparency?: number;
  waveformStyle?: "bars" | "dots";
  animationLevel?: AnimationLevel;
  reducedMotion?: boolean;
  onStop?: () => void;
  onCancel?: () => void;
  onCopyPreserved?: (text: string) => void;
}

function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function FloatingWidget({
  state,
  writingMode,
  elapsedMs,
  levels,
  progressPercent = 0,
  liveTranscript,
  successMessage,
  errorMessage,
  preservedText,
  transparency = 0.96,
  waveformStyle = "bars",
  animationLevel = "normal",
  reducedMotion = false,
  onStop,
  onCancel,
  onCopyPreserved,
}: FloatingWidgetProps) {
  if (state === "hidden") {
    return null;
  }

  const label = (() => {
    switch (state) {
      case "appearing":
        return "Ready…";
      case "recording":
      case "recording_live":
        return formatDuration(elapsedMs);
      case "processing":
        return progressPercent > 0 ? `Transcribing ${Math.round(progressPercent)}%` : "Transcribing…";
      case "enhancing":
        return "Refining…";
      case "inserting":
        return "Inserting…";
      case "success":
        return successMessage || "Inserted";
      case "error":
        return errorMessage || "Something went wrong";
      case "cancelled":
        return "Cancelled";
    }
  })();

  const dotColor =
    state === "recording" || state === "recording_live"
      ? "var(--jy-status-error)"
      : state === "success"
        ? "var(--jy-status-success)"
        : state === "error"
          ? "var(--jy-status-error)"
          : state === "cancelled"
            ? "var(--jy-text-muted)"
            : "var(--jy-accent-dark)";

  return (
    <div className="w-full h-full p-1 bg-transparent">
      <div
        role="status"
        aria-live="polite"
        data-widget-state={state}
        data-animation-level={reducedMotion ? "none" : animationLevel}
        style={{
          opacity: Math.max(0.75, Math.min(1, transparency)),
          boxShadow: "0 4px 14px -4px rgba(23, 23, 23, 0.16)",
        }}
        className="flex flex-col justify-center gap-1.5 w-full h-full rounded-[var(--jy-radius-lg)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-4 py-2 text-[var(--jy-text-primary)] select-none"
      >
        <div className="flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <span
              aria-hidden="true"
              style={{ backgroundColor: dotColor }}
              className="h-2.5 w-2.5 rounded-full shrink-0"
            />
            {state === "recording" || state === "recording_live" ? (
              <RealWaveform
                samples={levels}
                style={waveformStyle}
                animationLevel={animationLevel}
                reducedMotion={reducedMotion}
              />
            ) : null}
            <span className="text-xs font-medium truncate">{label}</span>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-secondary)]/65 px-2 py-0.5 text-[10px] font-medium capitalize text-[var(--jy-text-secondary)]">
              {writingMode}
            </span>
            {(state === "recording" || state === "recording_live") && onStop ? (
              <button
                type="button"
                onClick={onStop}
                aria-label="Stop recording"
                className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-2.5 py-0.5 text-[10px] font-medium cursor-pointer"
              >
                Stop
              </button>
            ) : null}
            {(state === "recording" || state === "recording_live" || state === "processing") && onCancel ? (
              <button
                type="button"
                onClick={onCancel}
                aria-label="Cancel operation"
                className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] text-[var(--jy-text-secondary)] cursor-pointer"
              >
                Cancel
              </button>
            ) : null}
            {state === "error" && preservedText && onCopyPreserved ? (
              <button
                type="button"
                onClick={() => onCopyPreserved(preservedText)}
                className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-2.5 py-0.5 text-[10px] font-medium cursor-pointer"
              >
                Copy
              </button>
            ) : null}
          </div>
        </div>

        {state === "recording_live" && liveTranscript ? (
          <p className="text-[11px] text-[var(--jy-text-secondary)] truncate">{liveTranscript}</p>
        ) : null}
      </div>
    </div>
  );
}
