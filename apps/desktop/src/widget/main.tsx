import { StrictMode, useEffect, useRef, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import type { AnimationLevel, WritingMode } from "@shared/contracts/ipc";
import { FloatingWidget } from "./FloatingWidget";
import {
  createInitialWidgetState,
  reduceWidgetState,
  type WidgetAction,
  type WidgetViewState,
} from "./widgetStateMachine";
import { desktopApi, isTauriRuntime, type WidgetPreferences } from "../lib/tauriBridge";
import "../index.css";

const WAVEFORM_BARS = 18;
const WATCHDOG_TIMEOUT_MS = 35_000;

function WidgetApp() {
  const [view, setView] = useState<WidgetViewState>(() =>
    createInitialWidgetState(WAVEFORM_BARS),
  );
  const viewRef = useRef<WidgetViewState>(view);
  const expandedRef = useRef(false);
  const hideTimerRef = useRef<number | null>(null);
  const watchdogRef = useRef<number | null>(null);
  const dispatchRef = useRef<((action: WidgetAction) => void) | null>(null);
  const [prefs, setPrefs] = useState<WidgetPreferences>({
    position: "bottom_center",
    size: "normal",
    transparency: 0.96,
    animation_level: "normal",
    reduced_motion: false,
    waveform_style: "bars",
  });

  useEffect(() => {
    viewRef.current = view;
    if (!isTauriRuntime()) return;
    const shouldExpand = view.state === "recording_live" && Boolean(view.liveTranscript?.trim());
    if (shouldExpand !== expandedRef.current) {
      expandedRef.current = shouldExpand;
      void desktopApi.setWidgetExpanded(shouldExpand).catch(() => {});
    }
  }, [view]);

  useEffect(() => {
    const clearTimers = () => {
      if (hideTimerRef.current !== null) {
        window.clearTimeout(hideTimerRef.current);
        hideTimerRef.current = null;
      }
      if (watchdogRef.current !== null) {
        window.clearTimeout(watchdogRef.current);
        watchdogRef.current = null;
      }
    };

    const scheduleHide = (delayMs: number) => {
      if (hideTimerRef.current !== null) window.clearTimeout(hideTimerRef.current);
      hideTimerRef.current = window.setTimeout(() => {
        hideTimerRef.current = null;
        // Guard against a new recording starting right as an older hide timer fires.
        if (viewRef.current.activeOpId !== null) return;
        const next = { ...viewRef.current, state: "hidden" as const };
        viewRef.current = next;
        setView(next);
        void desktopApi.hideWidget();
      }, delayMs);
    };

    const applyAction = (action: WidgetAction) => {
      const { next, clearTimers: shouldClear, scheduleHideMs, armWatchdog } =
        reduceWidgetState(viewRef.current, action, WAVEFORM_BARS);
      viewRef.current = next;
      setView(next);
      if (shouldClear) clearTimers();
      if (armWatchdog) {
        if (watchdogRef.current !== null) window.clearTimeout(watchdogRef.current);
        watchdogRef.current = window.setTimeout(() => {
          watchdogRef.current = null;
          applyAction({ type: "timeout" });
        }, WATCHDOG_TIMEOUT_MS);
      }
      if (typeof scheduleHideMs === "number") {
        scheduleHide(scheduleHideMs);
      }
    };
    dispatchRef.current = applyAction;

    const prefersReduced =
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (prefersReduced) {
      setPrefs((p) => ({ ...p, reduced_motion: true }));
    }

    if (!isTauriRuntime()) {
      const preview = { ...viewRef.current, state: "appearing" as const };
      viewRef.current = preview;
      setView(preview);
      return;
    }

    let disposed = false;

    // Hydrate current writing mode and appearance prefs immediately on mount.
    void desktopApi
      .getWidgetInitState()
      .then((init) => {
        if (disposed) return;
        setPrefs((prev) => ({ ...init.prefs, reduced_motion: prev.reduced_motion || init.prefs.reduced_motion }));
        const next = { ...viewRef.current, writingMode: init.writing_mode };
        viewRef.current = next;
        setView(next);
      })
      .catch(() => {
        // Ignore if shell isn't ready yet; events will update state.
      });

    const unlisteners: Array<() => void> = [];
    const register = (p: Promise<() => void>) => {
      void p.then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisteners.push(fn);
        }
      });
    };

    register(
      listen<{ event: string; operation_id?: string; payload: Record<string, unknown> }>(
        "ipc://event",
        ({ payload: ev }) => {
          applyAction({
            type: "ipc",
            event: ev.event,
            operationId: ev.operation_id,
            payload: ev.payload,
          });
        },
      ),
    );

    register(
      listen<{
        ok: boolean;
        operation_id?: string;
        strategy?: string;
        message?: string;
        error?: string;
        text?: string;
      }>("insertion://result", ({ payload }) => {
        applyAction({
          type: "insertion_result",
          operationId: payload.operation_id,
          payload: payload as unknown as Record<string, unknown>,
        });
      }),
    );

    register(
      listen<{ operation_id?: string; text?: string }>(
        "insertion://preview",
        ({ payload }) => {
          applyAction({
            type: "insertion_preview",
            operationId: payload.operation_id,
            payload: payload as unknown as Record<string, unknown>,
          });
        },
      ),
    );

    register(
      listen<WritingMode>("settings://writing-mode", ({ payload }) => {
        const next = { ...viewRef.current, writingMode: payload };
        viewRef.current = next;
        setView(next);
      }),
    );

    register(
      listen<WidgetPreferences>("settings://widget-prefs", ({ payload }) => {
        setPrefs(payload);
      }),
    );

    return () => {
      disposed = true;
      clearTimers();
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  return (
    <FloatingWidget
      state={view.state}
      writingMode={view.writingMode}
      elapsedMs={view.elapsedMs}
      levels={view.levels}
      progressPercent={view.progress}
      liveTranscript={view.liveTranscript}
      successMessage={view.successMessage}
      errorMessage={view.errorMessage}
      preservedText={view.preservedText}
      isPreview={view.isPreview}
      transparency={prefs.transparency}
      waveformStyle={prefs.waveform_style}
      animationLevel={prefs.animation_level as AnimationLevel}
      reducedMotion={prefs.reduced_motion}
      onStop={() => {
        if (isTauriRuntime()) {
          void desktopApi.stopRecording().catch((err) => {
            console.error("[widget] stopRecording failed:", err);
          });
        }
      }}
      onCancel={() => {
        if (isTauriRuntime() && view.activeOpId) {
          void desktopApi.cancelOperation(view.activeOpId).catch((err) => {
            console.error("[widget] cancelOperation failed:", err);
          });
        }
      }}
      onCopyPreserved={(text) => {
        const copyPromise = isTauriRuntime()
          ? desktopApi.copyRecentTranscript(text)
          : (navigator.clipboard?.writeText(text) ?? Promise.resolve());
        void copyPromise
          .then(() => {
            dispatchRef.current?.({ type: "copied" });
          })
          .catch(() => {
            void navigator.clipboard?.writeText(text).finally(() => {
              dispatchRef.current?.({ type: "copied" });
            });
          });
      }}
      onDismiss={() => {
        dispatchRef.current?.({ type: "dismiss" });
        if (isTauriRuntime()) void desktopApi.hideWidget();
      }}
    />
  );
}

const el = document.getElementById("widget-root");
if (!el) throw new Error("#widget-root missing");
const win = window as unknown as { __jusyapWidgetRoot?: Root };
if (!win.__jusyapWidgetRoot) {
  win.__jusyapWidgetRoot = createRoot(el);
}
win.__jusyapWidgetRoot.render(
  <StrictMode>
    <WidgetApp />
  </StrictMode>,
);
