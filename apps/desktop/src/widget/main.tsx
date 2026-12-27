import { StrictMode, useEffect, useRef, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import type { AnimationLevel, WidgetState, WritingMode } from "@shared/contracts/ipc";
import { FloatingWidget } from "./FloatingWidget";
import { desktopApi, isTauriRuntime, type WidgetPreferences } from "../lib/tauriBridge";
import "../index.css";

const WAVEFORM_BARS = 18;
const EMPTY_LEVELS = Array.from({ length: WAVEFORM_BARS }, () => 0);

function WidgetApp() {
  const [state, setState] = useState<WidgetState>("hidden");
  const [writingMode, setWritingMode] = useState<WritingMode>("smart");
  const [elapsedMs, setElapsedMs] = useState(0);
  const [levels, setLevels] = useState<number[]>(EMPTY_LEVELS);
  const [progress, setProgress] = useState(0);
  const [successMessage, setSuccessMessage] = useState<string | undefined>(undefined);
  const [errorMessage, setErrorMessage] = useState<string | undefined>(undefined);
  const [preservedText, setPreservedText] = useState<string | undefined>(undefined);
  const [operationId, setOperationId] = useState<string | null>(null);
  const hideTimerRef = useRef<number | null>(null);
  const watchdogRef = useRef<number | null>(null);
  const [prefs, setPrefs] = useState<WidgetPreferences>({
    position: "bottom_center",
    size: "normal",
    transparency: 0.96,
    animation_level: "normal",
    reduced_motion: false,
    waveform_style: "bars",
  });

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
        setState("hidden");
        void desktopApi.hideWidget();
      }, delayMs);
    };

    const armWatchdog = () => {
      if (watchdogRef.current !== null) window.clearTimeout(watchdogRef.current);
      watchdogRef.current = window.setTimeout(() => {
        watchdogRef.current = null;
        setErrorMessage("Request timed out");
        setState("error");
        scheduleHide(2500);
      }, 20_000);
    };

    const prefersReduced =
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (prefersReduced) {
      setPrefs((p) => ({ ...p, reduced_motion: true }));
    }

    if (!isTauriRuntime()) {
      setState("appearing");
      return;
    }

    let disposed = false;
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

    register(listen<{ event: string; operation_id?: string; payload: Record<string, unknown> }>(
      "ipc://event",
      ({ payload: ev }) => {
        if (ev.event === "recording.started") {
          clearTimers();
          setOperationId(ev.operation_id ?? null);
          setLevels(EMPTY_LEVELS);
          setElapsedMs(0);
          setProgress(0);
          setSuccessMessage(undefined);
          setErrorMessage(undefined);
          setPreservedText(undefined);
          setState("recording");
        } else if (ev.event === "audio.level") {
          const rms = Number(ev.payload.rms ?? 0);
          const ms = Number(ev.payload.elapsed_ms ?? 0);
          setElapsedMs(ms);
          setLevels((prev) => [...prev.slice(1), rms]);
        } else if (ev.event === "recording.stopped") {
          setProgress(0);
          setState("processing");
          armWatchdog();
        } else if (ev.event === "transcription.progress") {
          setProgress(Number(ev.payload.percent ?? 0));
          setState("processing");
          armWatchdog();
        } else if (ev.event === "transcription.completed") {
          const text = String(ev.payload.transcript ?? "").trim();
          if (!text) {
            clearTimers();
            setErrorMessage("No speech detected");
            setState("error");
            scheduleHide(1500);
          } else {
            setProgress(100);
            setState("enhancing");
            armWatchdog();
          }
        } else if (ev.event === "enhancement.started") {
          setState("enhancing");
          armWatchdog();
        } else if (ev.event === "insertion.request") {
          setState("inserting");
          armWatchdog();
        } else if (ev.event === "operation.cancelled") {
          clearTimers();
          setLevels(EMPTY_LEVELS);
          setState("cancelled");
          scheduleHide(900);
        } else if (ev.event === "engine.error") {
          clearTimers();
          setErrorMessage(String(ev.payload.message ?? "Engine error"));
          setState("error");
          scheduleHide(3500);
        }
      },
    ));

    register(listen<{ ok: boolean; strategy?: string; message?: string; error?: string; text?: string }>(
      "insertion://result",
      ({ payload }) => {
        clearTimers();
        if (payload.ok) {
          const isClipboardFallback = payload.strategy === "clipboard_only";
          setSuccessMessage(
            payload.message ?? (isClipboardFallback ? "Copied · press Ctrl+V" : undefined),
          );
          setState("success");
          scheduleHide(isClipboardFallback ? 2600 : 1500);
        } else {
          setSuccessMessage(undefined);
          setErrorMessage(payload.error ?? "Insertion failed");
          setPreservedText(payload.text);
          setState("error");
        }
      },
    ));

    register(listen<{ text?: string }>("insertion://preview", ({ payload }) => {
      clearTimers();
      setErrorMessage("Ready to copy");
      setPreservedText(payload.text);
      setState("error");
    }));

    register(listen<WritingMode>("settings://writing-mode", ({ payload }) => {
      setWritingMode(payload);
    }));

    register(listen<WidgetPreferences>("settings://widget-prefs", ({ payload }) => {
      setPrefs(payload);
    }));

    return () => {
      disposed = true;
      clearTimers();
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  return (
    <FloatingWidget
      state={state}
      writingMode={writingMode}
      elapsedMs={elapsedMs}
      levels={levels}
      progressPercent={progress}
      successMessage={successMessage}
      errorMessage={errorMessage}
      preservedText={preservedText}
      transparency={prefs.transparency}
      waveformStyle={prefs.waveform_style}
      animationLevel={prefs.animation_level as AnimationLevel}
      reducedMotion={prefs.reduced_motion}
      onStop={() => {
        if (isTauriRuntime()) void desktopApi.stopRecording();
      }}
      onCancel={() => {
        if (isTauriRuntime() && operationId) void desktopApi.cancelOperation(operationId);
      }}
      onCopyPreserved={(text) => {
        void navigator.clipboard?.writeText(text);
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
