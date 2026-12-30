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
  isPreview?: boolean;
  transparency?: number;
  waveformStyle?: "bars" | "dots";
  animationLevel?: AnimationLevel;
  reducedMotion?: boolean;
  onStop?: () => void;
  onCancel?: () => void;
  onCopyPreserved?: (text: string) => void;
  onDismiss?: () => void;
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
  isPreview = false,
  transparency = 0.96,
  waveformStyle = "bars",
  animationLevel = "normal",
  reducedMotion = false,
  onStop,
  onCancel,
  onCopyPreserved,
  onDismiss,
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

  const isRecording = state === "recording" || state === "recording_live";
  const showCopyAction = Boolean(state === "error" && preservedText && onCopyPreserved);
  const showRecordingActions = Boolean(isRecording && (onStop || onCancel));
  const clampedAlpha = Math.round(Math.max(0.82, Math.min(1, transparency)) * 100);

  const dotColor =
    isRecording
      ? "var(--jy-status-error)"
      : state === "success"
        ? "var(--jy-status-success)"
        : state === "error" && !isPreview
          ? "var(--jy-status-error)"
          : state === "cancelled"
            ? "var(--jy-text-muted)"
            : "var(--jy-accent-dark)";

  const hasLiveText = Boolean(state === "recording_live" && liveTranscript?.trim());

  return (
    <div className="w-full h-full p-1 bg-transparent">
      <div
        role="status"
        aria-live="polite"
        data-widget-state={state}
        data-animation-level={reducedMotion ? "none" : animationLevel}
        style={{
          // Apply translucency strictly to the surface background instead of container `opacity`
          // so WebView2 never forces a flickering offscreen compositor layer and text/badges stay
          // razor-sharp across all laptop GPUs and wallpapers.
          backgroundColor:
            clampedAlpha >= 99
              ? "var(--jy-surface)"
              : `color-mix(in srgb, var(--jy-surface) ${clampedAlpha}%, transparent)`,
          boxShadow: "0 4px 14px -4px rgba(23, 23, 23, 0.16)",
        }}
        className="flex flex-col justify-center gap-1 w-full h-full overflow-hidden rounded-[var(--jy-radius-lg)] border border-[var(--jy-border)] px-3.5 py-1.5 text-[var(--jy-text-primary)] select-none"
      >
        <div className="flex items-center justify-between gap-2 min-w-0">
          <div className="flex items-center gap-2 min-w-0 flex-1 overflow-hidden">
            <span
              aria-hidden="true"
              style={{ backgroundColor: dotColor }}
              className="h-2.5 w-2.5 rounded-full shrink-0"
            />
            {isRecording ? (
              <div className="min-w-0 flex-1 max-w-[112px] overflow-hidden">
                <RealWaveform
                  samples={levels}
                  style={waveformStyle}
                  animationLevel={animationLevel}
                  reducedMotion={reducedMotion}
                />
              </div>
            ) : null}
            <span
              className={`text-xs font-medium text-[var(--jy-text-primary)] ${
                isRecording ? "shrink-0 tabular-nums" : "truncate"
              }`}
            >
              {label}
            </span>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            {!showCopyAction && !showRecordingActions ? (
              <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-secondary)] px-2 py-0.5 text-[10px] font-medium capitalize text-[var(--jy-text-primary)]">
                {writingMode}
              </span>
            ) : null}
            {isRecording && onStop ? (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onStop();
                }}
                aria-label="Stop recording"
                className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-2.5 py-0.5 text-[10px] font-medium cursor-pointer hover:opacity-90"
              >
                Stop
              </button>
            ) : null}
            {(isRecording || state === "processing") && onCancel ? (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onCancel();
                }}
                aria-label="Cancel operation"
                className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] text-[var(--jy-text-primary)] cursor-pointer hover:bg-[var(--jy-secondary)]"
              >
                Cancel
              </button>
            ) : null}
            {showCopyAction && preservedText && onCopyPreserved ? (
              <button
                type="button"
                onClick={() => onCopyPreserved(preservedText)}
                className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-2.5 py-0.5 text-[10px] font-medium cursor-pointer"
              >
                Copy
              </button>
            ) : null}
            {state === "error" && onDismiss ? (
              <button
                type="button"
                onClick={onDismiss}
                aria-label="Dismiss notification"
                title="Dismiss"
                className="inline-flex h-5 w-5 items-center justify-center rounded-full border border-[var(--jy-border)] text-[11px] leading-none text-[var(--jy-text-secondary)] hover:text-[var(--jy-text-primary)] cursor-pointer"
              >
                ×
              </button>
            ) : null}
          </div>
        </div>

        {hasLiveText ? (
          <p className="text-[11px] leading-4 text-[var(--jy-text-secondary)] truncate w-full">
            {liveTranscript}
          </p>
        ) : null}
      </div>
    </div>
  );
}
