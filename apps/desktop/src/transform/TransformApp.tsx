import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { RealWaveform } from "../widget/RealWaveform";
import {
  desktopApi,
  isTauriRuntime,
  type TransformSession,
} from "../lib/tauriBridge";

const EMPTY_LEVELS = Array.from({ length: 18 }, () => 0);

const EMPTY_SESSION: TransformSession = {
  phase: "idle",
  operation_id: null,
  target_hwnd: null,
  target_app_name: null,
  selected_text: "",
  instruction: "",
  transformed_text: "",
  message: null,
  error: null,
  can_replace: false,
  is_deletion: false,
};

function phaseLabel(phase: TransformSession["phase"], isDeletion?: boolean): string {
  switch (phase) {
    case "capturing_selection":
      return "Capturing selection…";
    case "selection_captured":
      return "Ready to transform";
    case "recording_instruction":
      return "Listening for instruction…";
    case "transcribing_instruction":
      return "Transcribing instruction…";
    case "processing_transformation":
      return "Transforming text…";
    case "preview_ready":
      return isDeletion ? "Confirm deletion" : "Review transformation";
    case "replacing_selection":
      return isDeletion ? "Deleting selection…" : "Replacing selection…";
    case "success":
      return "Done";
    case "error":
      return "Something went wrong";
    case "cancelled":
      return "Cancelled";
    default:
      return "Transform";
  }
}

export interface TransformViewProps {
  initialSession?: TransformSession;
}

export function TransformApp({ initialSession }: TransformViewProps) {
  const inTauri = isTauriRuntime();
  const [session, setSession] = useState<TransformSession>(initialSession ?? EMPTY_SESSION);
  const [levels, setLevels] = useState<number[]>(EMPTY_LEVELS);
  const [viewTab, setViewTab] = useState<"result" | "original">("result");
  const [typedInstruction, setTypedInstruction] = useState("");
  const [sourceDraft, setSourceDraft] = useState(initialSession?.selected_text ?? "");
  const [localNotice, setLocalNotice] = useState<string | null>(null);

  useEffect(() => {
    setSourceDraft(session.selected_text);
  }, [session.selected_text]);

  useEffect(() => {
    if (session.phase === "preview_ready") {
      setViewTab(session.is_deletion ? "original" : "result");
    }
  }, [session.phase, session.is_deletion]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (inTauri) void desktopApi.transformCancel();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [inTauri]);

  useEffect(() => {
    if (!inTauri) return;
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    void desktopApi.transformGetState().then((s) => {
      if (!disposed) setSession(s);
    });

    void listen<TransformSession>("transform://state", ({ payload }) => {
      if (disposed) return;
      setSession(payload);
      setLocalNotice(null);
      if (payload.phase === "recording_instruction") {
        setLevels(EMPTY_LEVELS);
      }
    }).then((fn) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    });

    void listen<{ event: string; operation_id?: string; payload: Record<string, unknown> }>(
      "ipc://event",
      ({ payload: ev }) => {
        if (disposed || ev.event !== "audio.level") return;
        setSession((cur) => {
          if (cur.phase !== "recording_instruction") return cur;
          if (ev.operation_id && cur.operation_id && ev.operation_id !== cur.operation_id) {
            return cur;
          }
          const rms = Number(ev.payload.rms ?? 0);
          setLevels((prev) => [...prev.slice(1), Number.isFinite(rms) ? rms : 0]);
          return cur;
        });
      },
    ).then((fn) => {
      if (disposed) fn();
      else unlisteners.push(fn);
    });

    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [inTauri]);

  const handleApplySourceIfNeeded = async () => {
    if (inTauri && sourceDraft !== session.selected_text) {
      await desktopApi.transformSetSelectedText(sourceDraft);
    }
  };

  const handleSubmitTyped = async (e: React.FormEvent) => {
    e.preventDefault();
    const inst = typedInstruction.trim();
    if (!inst) return;
    setLocalNotice(null);
    if (!inTauri) {
      setSession((cur) => ({
        ...cur,
        instruction: inst,
        transformed_text: cur.selected_text,
        phase: "preview_ready",
      }));
      return;
    }
    try {
      await handleApplySourceIfNeeded();
      await desktopApi.transformSubmitInstruction(inst);
      setTypedInstruction("");
    } catch (err) {
      setLocalNotice(err instanceof Error ? err.message : String(err));
    }
  };

  const handleTryAgainVoice = async () => {
    setLocalNotice(null);
    if (!inTauri) return;
    try {
      await handleApplySourceIfNeeded();
      await desktopApi.transformStartRecording();
    } catch (err) {
      setLocalNotice(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopy = async () => {
    const text = session.transformed_text || session.selected_text;
    if (!text) return;
    try {
      if (inTauri) {
        await desktopApi.copyRecentTranscript(text);
      } else {
        await navigator.clipboard?.writeText(text);
      }
      setLocalNotice("Copied to clipboard.");
    } catch (err) {
      setLocalNotice(err instanceof Error ? err.message : String(err));
    }
  };

  const handleReplace = async () => {
    setLocalNotice(null);
    if (!inTauri) return;
    try {
      setLocalNotice(await desktopApi.transformReplace());
    } catch (err) {
      setLocalNotice(err instanceof Error ? err.message : String(err));
    }
  };

  const isBusy =
    session.phase === "capturing_selection" ||
    session.phase === "transcribing_instruction" ||
    session.phase === "processing_transformation" ||
    session.phase === "replacing_selection";

  const isDeletionPreview = session.phase === "preview_ready" && Boolean(session.is_deletion);

  const dotColor =
    session.phase === "recording_instruction" || session.phase === "error" || isDeletionPreview
      ? "var(--jy-status-error)"
      : session.phase === "preview_ready" || session.phase === "success"
        ? "var(--jy-status-success)"
        : "var(--jy-accent-dark)";

  return (
    <div className="w-full h-full p-1.5 bg-transparent">
      <div
        role="dialog"
        aria-label="JusYap Text Transformation"
        className="w-full h-full flex flex-col rounded-[var(--jy-radius-lg)] border border-[var(--jy-border)] bg-[var(--jy-surface)] text-[var(--jy-text-primary)] overflow-hidden"
        style={{ boxShadow: "var(--jy-shadow-widget)" }}
      >
        {/* Header */}
        <header className="flex items-center justify-between gap-2 px-4 py-3 border-b border-[var(--jy-border-subtle)]">
          <div className="flex items-center gap-2 min-w-0">
            <span
              aria-hidden="true"
              style={{ backgroundColor: dotColor }}
              className="h-2.5 w-2.5 rounded-full shrink-0"
            />
            <span className="text-xs font-semibold truncate">
              {phaseLabel(session.phase, session.is_deletion)}
            </span>
            {session.target_app_name ? (
              <span className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] font-medium text-[var(--jy-accent-dark)] truncate">
                {session.target_app_name}
              </span>
            ) : null}
          </div>
          <button
            type="button"
            onClick={() => {
              if (inTauri) void desktopApi.transformCancel();
            }}
            className="text-[11px] text-[var(--jy-text-muted)] hover:text-[var(--jy-text-primary)] cursor-pointer shrink-0"
          >
            Cancel
          </button>
        </header>

        {/* Body */}
        <div className="flex-1 min-h-0 overflow-y-auto px-4 py-3 space-y-3 text-xs">
          {session.phase === "recording_instruction" ? (
            <div className="flex items-center justify-between gap-3 rounded-[var(--jy-radius-md)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3.5 py-2.5">
              <div className="flex items-center gap-3 min-w-0">
                <RealWaveform
                  samples={levels}
                  style="bars"
                  animationLevel="normal"
                  reducedMotion={false}
                />
                <span className="text-xs text-[var(--jy-text-secondary)] truncate">
                  Speak your instruction…
                </span>
              </div>
              <button
                type="button"
                onClick={() => {
                  if (inTauri) void desktopApi.transformStopRecording();
                }}
                className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1 text-[11px] font-medium cursor-pointer shrink-0"
              >
                Stop
              </button>
            </div>
          ) : null}

          {session.instruction ? (
            <div className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2.5 py-1.5 text-[11px] text-[var(--jy-text-secondary)]">
              <span className="font-medium text-[var(--jy-text-primary)]">Instruction:</span>{" "}
              {session.instruction}
            </div>
          ) : null}

          {session.error ? (
            <p
              role="alert"
              className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-[11px] text-[var(--jy-status-error)]"
            >
              {session.error}
            </p>
          ) : null}

          {session.message || localNotice ? (
            <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3 py-2 text-[11px] text-[var(--jy-text-secondary)]">
              {localNotice || session.message}
            </p>
          ) : null}

          {session.phase === "preview_ready" ? (
            isDeletionPreview ? (
              <div className="space-y-2.5">
                <div
                  role="alert"
                  className="rounded-[var(--jy-radius-md)] border border-[var(--jy-status-warning)]/45 bg-[var(--jy-status-warning)]/10 px-3 py-2.5 space-y-1"
                >
                  <p className="text-xs font-semibold text-[var(--jy-status-warning)]">
                    Warning: this will delete your selected text
                  </p>
                  <p className="text-[11px] leading-relaxed text-[var(--jy-text-secondary)]">
                    Your instruction asks to remove the entire selection. Nothing has been
                    deleted yet — review the text below or click Cancel to keep it.
                  </p>
                </div>
                <div className="space-y-1">
                  <span className="text-[11px] font-medium text-[var(--jy-text-secondary)]">
                    Text to be deleted
                  </span>
                  <div className="rounded-[var(--jy-radius-md)] border border-[var(--jy-status-error)]/30 bg-[var(--jy-bg)] p-3 max-h-36 overflow-y-auto whitespace-pre-wrap break-words leading-relaxed line-through decoration-[var(--jy-status-error)]/60 text-[var(--jy-text-secondary)]">
                    {session.selected_text}
                  </div>
                </div>
                {!session.can_replace ? (
                  <p className="text-[11px] text-[var(--jy-text-muted)]">
                    No original target window is active — delete the selection manually.
                  </p>
                ) : null}
              </div>
            ) : (
              <div className="space-y-2">
                <div className="inline-flex rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-bg)] p-0.5 text-[11px]">
                  <button
                    type="button"
                    aria-pressed={viewTab === "result"}
                    onClick={() => setViewTab("result")}
                    className={`rounded-[var(--jy-radius-pill)] px-3 py-1 font-medium cursor-pointer ${
                      viewTab === "result"
                        ? "bg-[var(--jy-text-primary)] text-[var(--jy-surface)]"
                        : "text-[var(--jy-text-secondary)]"
                    }`}
                  >
                    Result
                  </button>
                  <button
                    type="button"
                    aria-pressed={viewTab === "original"}
                    onClick={() => setViewTab("original")}
                    className={`rounded-[var(--jy-radius-pill)] px-3 py-1 font-medium cursor-pointer ${
                      viewTab === "original"
                        ? "bg-[var(--jy-text-primary)] text-[var(--jy-surface)]"
                        : "text-[var(--jy-text-secondary)]"
                    }`}
                  >
                    Original
                  </button>
                </div>

                <div className="rounded-[var(--jy-radius-md)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] p-3 max-h-44 overflow-y-auto whitespace-pre-wrap break-words leading-relaxed">
                  {viewTab === "result" ? session.transformed_text : session.selected_text}
                </div>
              </div>
            )
          ) : (
            <label className="block space-y-1">
              <span className="text-[11px] font-medium text-[var(--jy-text-secondary)]">
                Selected text
              </span>
              <textarea
                value={sourceDraft}
                onChange={(e) => setSourceDraft(e.target.value)}
                rows={4}
                placeholder="Paste or type the text you want to transform…"
                className="w-full rounded-[var(--jy-radius-md)] border border-[var(--jy-border)] bg-[var(--jy-bg)] p-2.5 text-xs resize-none"
              />
            </label>
          )}

          {/* Optional typed instruction fallback */}
          {!isBusy && session.phase !== "recording_instruction" ? (
            <form onSubmit={(e) => void handleSubmitTyped(e)} className="flex gap-2">
              <input
                type="text"
                value={typedInstruction}
                onChange={(e) => setTypedInstruction(e.target.value)}
                placeholder="Type an instruction (e.g. Make shorter)…"
                className="flex-1 min-w-0 rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-2.5 py-1.5 text-[11px]"
              />
              <button
                type="submit"
                disabled={!typedInstruction.trim() || !sourceDraft.trim()}
                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-[11px] font-medium hover:bg-[var(--jy-secondary)]/55 disabled:opacity-45 cursor-pointer"
              >
                Apply
              </button>
            </form>
          ) : null}

          <p className="text-[10px] text-[var(--jy-text-muted)]">
            Selected text and instructions stay in memory only and may be sent to your configured
            AI provider.
          </p>
        </div>

        {/* Footer actions */}
        <footer className="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 border-t border-[var(--jy-border-subtle)] bg-[var(--jy-bg)]/45">
          <div className="flex items-center gap-2">
            {!isBusy && session.phase !== "recording_instruction" ? (
              <button
                type="button"
                onClick={() => void handleTryAgainVoice()}
                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-1.5 text-[11px] font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
              >
                {session.phase === "preview_ready" ? "Try again" : "Speak"}
              </button>
            ) : null}
            {session.transformed_text || session.selected_text ? (
              <button
                type="button"
                onClick={() => void handleCopy()}
                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface)] px-3 py-1.5 text-[11px] font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
              >
                {isDeletionPreview ? "Copy original" : "Copy"}
              </button>
            ) : null}
          </div>

          {session.phase === "preview_ready" && session.can_replace ? (
            <button
              type="button"
              onClick={() => void handleReplace()}
              className={`rounded-[var(--jy-radius-sm)] px-4 py-1.5 text-[11px] font-medium hover:opacity-90 cursor-pointer ${
                isDeletionPreview
                  ? "bg-[var(--jy-status-error)] text-white"
                  : "bg-[var(--jy-text-primary)] text-[var(--jy-surface)]"
              }`}
            >
              {isDeletionPreview ? "Delete selection" : "Replace"}
            </button>
          ) : null}
        </footer>
      </div>
    </div>
  );
}
