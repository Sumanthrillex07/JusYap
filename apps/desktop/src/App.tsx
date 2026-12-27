import { useCallback, useEffect, useState } from "react";
import {
  DEFAULT_APP_WRITING_MODES,
  ENHANCEMENT_PROVIDER_ORDER,
  IPC_PROTOCOL_VERSION,
  type ThemePreference,
  type WritingMode,
} from "@shared/contracts/ipc";
import { useTheme } from "./hooks/useTheme";
import {
  desktopApi,
  isTauriRuntime,
  type AppInfo,
  type EngineHealth,
  type SupervisorStatus,
} from "./lib/tauriBridge";

type SectionId =
  | "general"
  | "voice"
  | "shortcuts"
  | "transcription"
  | "ai-models"
  | "writing"
  | "applications"
  | "appearance"
  | "privacy"
  | "about";

const NAV_ITEMS: ReadonlyArray<{
  id: SectionId;
  label: string;
  phase?: string;
}> = [
  { id: "general", label: "General" },
  { id: "voice", label: "Voice", phase: "P2" },
  { id: "shortcuts", label: "Shortcuts", phase: "P2" },
  { id: "transcription", label: "Transcription", phase: "P3" },
  { id: "ai-models", label: "AI Models", phase: "P4" },
  { id: "writing", label: "Writing", phase: "P4" },
  { id: "applications", label: "Applications", phase: "P6" },
  { id: "appearance", label: "Appearance" },
  { id: "privacy", label: "Privacy", phase: "P7" },
  { id: "about", label: "About" },
];

const WRITING_MODE_OPTIONS: ReadonlyArray<{
  value: WritingMode;
  label: string;
  summary: string;
}> = [
  { value: "standard", label: "Standard", summary: "Spelling & basic grammar, minimal edits." },
  { value: "smart", label: "Smart", summary: "Clearer structure and fewer repetitions." },
  { value: "professional", label: "Professional", summary: "Polished workplace and email tone." },
  { value: "developer", label: "Developer", summary: "Preserves code, commands, paths, and APIs." },
  { value: "casual", label: "Casual", summary: "Warm, natural, conversational phrasing." },
];

const THEME_OPTIONS: ReadonlyArray<{ value: ThemePreference; label: string }> = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "System" },
];

export function App() {
  const { preference, resolvedTheme, setPreference } = useTheme();
  const [section, setSection] = useState<SectionId>("general");
  const inTauri = isTauriRuntime();

  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [writingMode, setWritingMode] = useState<WritingMode>("smart");
  const [minimizeToTray, setMinimizeToTray] = useState(true);
  const [engineStatus, setEngineStatus] = useState<SupervisorStatus | null>(null);
  const [health, setHealth] = useState<EngineHealth | null>(null);
  const [engineError, setEngineError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const loadDesktopState = useCallback(async () => {
    if (!inTauri) return;
    try {
      const [info, snapshot] = await Promise.all([
        desktopApi.getAppInfo(),
        desktopApi.getSettingsSnapshot(),
      ]);
      setAppInfo(info);
      setWritingMode(snapshot.default_writing_mode);
      setMinimizeToTray(snapshot.minimize_to_tray);
      setEngineStatus(snapshot.engine);
      setEngineError(snapshot.engine.last_error);
      if (snapshot.engine.state === "ready") {
        const h = await desktopApi.getEngineHealth();
        setHealth(h);
      }
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  }, [inTauri]);

  useEffect(() => {
    void loadDesktopState();
  }, [loadDesktopState]);

  const handleRefreshHealth = async () => {
    if (!inTauri) return;
    setBusy(true);
    setEngineError(null);
    try {
      const [snapshot, h] = await Promise.all([
        desktopApi.getSettingsSnapshot(),
        desktopApi.getEngineHealth(),
      ]);
      setEngineStatus(snapshot.engine);
      setHealth(h);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRestartEngine = async () => {
    if (!inTauri) return;
    setBusy(true);
    setEngineError(null);
    try {
      const snapshot = await desktopApi.restartEngine();
      setEngineStatus(snapshot.engine);
      if (snapshot.engine.state === "ready") {
        setHealth(await desktopApi.getEngineHealth());
      }
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleWritingModeChange = async (mode: WritingMode) => {
    setWritingMode(mode);
    if (!inTauri) return;
    try {
      await desktopApi.setDefaultWritingMode(mode);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleMinimizeToTrayToggle = async (checked: boolean) => {
    setMinimizeToTray(checked);
    if (!inTauri) return;
    try {
      await desktopApi.setMinimizeToTray(checked);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const statusBadge = (() => {
    if (!inTauri) {
      return {
        label: "Browser Preview",
        tone: "border-[var(--jy-border)] text-[var(--jy-text-secondary)] bg-[var(--jy-secondary)]/60",
      };
    }
    const state = engineStatus?.state ?? "starting";
    if (state === "ready") {
      return {
        label: "Engine Ready",
        tone: "border-[var(--jy-status-success)]/35 text-[var(--jy-status-success)] bg-[var(--jy-status-success)]/10",
      };
    }
    if (state === "crashed") {
      return {
        label: "Engine Crashed",
        tone: "border-[var(--jy-status-error)]/35 text-[var(--jy-status-error)] bg-[var(--jy-status-error)]/10",
      };
    }
    return {
      label: `Engine ${state}`,
      tone: "border-[var(--jy-status-warning)]/35 text-[var(--jy-status-warning)] bg-[var(--jy-status-warning)]/10",
    };
  })();

  return (
    <div className="min-h-full flex flex-col md:flex-row bg-[var(--jy-bg)] text-[var(--jy-text-primary)]">
      {/* Sidebar */}
      <aside
        aria-label="Settings navigation"
        className="w-full md:w-60 shrink-0 border-b md:border-b-0 md:border-r border-[var(--jy-border-subtle)] bg-[var(--jy-surface)] px-4 py-5 flex flex-col justify-between gap-6"
      >
        <div className="space-y-5">
          <div className="flex items-center gap-2.5 px-2">
            <span
              aria-hidden="true"
              className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--jy-radius-sm)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] text-[var(--jy-accent-dark)] font-semibold text-xs"
            >
              JY
            </span>
            <div className="leading-tight">
              <p className="text-sm font-semibold tracking-tight">JusYap</p>
              <p className="text-[11px] text-[var(--jy-text-muted)]">Phase 1 · Desktop</p>
            </div>
          </div>

          <nav className="flex md:flex-col gap-1 overflow-x-auto md:overflow-visible pb-1 md:pb-0">
            {NAV_ITEMS.map((item) => {
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSection(item.id)}
                  aria-current={active ? "page" : undefined}
                  className={`flex items-center justify-between gap-2 whitespace-nowrap rounded-[var(--jy-radius-sm)] px-3 py-2 text-left text-xs font-medium transition-colors cursor-pointer ${
                    active
                      ? "bg-[var(--jy-accent-soft)] text-[var(--jy-text-primary)] border border-[var(--jy-border)]"
                      : "text-[var(--jy-text-secondary)] hover:bg-[var(--jy-secondary)]/55 hover:text-[var(--jy-text-primary)] border border-transparent"
                  }`}
                >
                  <span>{item.label}</span>
                  {item.phase ? (
                    <span className="font-code text-[10px] text-[var(--jy-text-muted)]">
                      {item.phase}
                    </span>
                  ) : null}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="hidden md:block space-y-2 px-2 pt-3 border-t border-[var(--jy-border-subtle)]">
          <span
            className={`inline-flex items-center rounded-[var(--jy-radius-pill)] border px-2.5 py-0.5 text-[11px] font-medium ${statusBadge.tone}`}
          >
            {statusBadge.label}
          </span>
          <p className="font-code text-[10px] text-[var(--jy-text-muted)]">
            IPC v{IPC_PROTOCOL_VERSION} · {resolvedTheme}
          </p>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 px-6 py-8 md:px-10 md:py-10 overflow-y-auto">
        <div className="mx-auto max-w-2xl space-y-6">
          <header className="space-y-1">
            <h1 className="text-2xl font-semibold tracking-tight text-[var(--jy-text-primary)]">
              {NAV_ITEMS.find((i) => i.id === section)?.label}
            </h1>
            <p className="text-xs text-[var(--jy-text-secondary)]">
              Speak naturally. Write effortlessly.
            </p>
          </header>

          {section === "general" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4" aria-labelledby="engine-heading">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <h2 id="engine-heading" className="text-sm font-semibold">
                      AI Engine Sidecar
                    </h2>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      Structured stdio JSON-RPC IPC — no local HTTP server.
                    </p>
                  </div>
                  <span
                    className={`rounded-[var(--jy-radius-pill)] border px-2.5 py-0.5 text-[11px] font-medium ${statusBadge.tone}`}
                  >
                    {statusBadge.label}
                  </span>
                </div>

                {!inTauri ? (
                  <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3.5 py-2.5 text-xs text-[var(--jy-text-secondary)]">
                    Opened outside the Tauri desktop shell. Launch with{" "}
                    <code className="font-code">npm run tauri dev</code> to supervise the live Python sidecar.
                  </p>
                ) : (
                  <div className="space-y-3">
                    <dl className="grid grid-cols-2 gap-3 text-xs">
                      <div className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] p-3 border border-[var(--jy-border-subtle)]">
                        <dt className="text-[var(--jy-text-muted)]">Launch mode</dt>
                        <dd className="font-code mt-0.5">{engineStatus?.launch_mode ?? "—"}</dd>
                      </div>
                      <div className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] p-3 border border-[var(--jy-border-subtle)]">
                        <dt className="text-[var(--jy-text-muted)]">Uptime</dt>
                        <dd className="font-code mt-0.5">
                          {health ? `${Math.round(health.uptime_ms / 1000)}s` : "—"}
                        </dd>
                      </div>
                    </dl>

                    {engineError ? (
                      <p
                        role="alert"
                        className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
                      >
                        {engineError}
                      </p>
                    ) : null}

                    <div className="flex flex-wrap gap-2">
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void handleRefreshHealth()}
                        className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface-elevated)] px-3.5 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 disabled:opacity-50 cursor-pointer"
                      >
                        Refresh Health
                      </button>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void handleRestartEngine()}
                        className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3.5 py-1.5 text-xs font-medium hover:opacity-90 disabled:opacity-50 cursor-pointer"
                      >
                        Restart Engine
                      </button>
                    </div>
                  </div>
                )}
              </section>

              <section className="jy-card p-5 space-y-3" aria-labelledby="mode-heading">
                <h2 id="mode-heading" className="text-sm font-semibold">
                  Default Writing Mode
                </h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Synced with the system tray menu inside the desktop app.
                </p>
                <div className="grid gap-2 sm:grid-cols-2">
                  {WRITING_MODE_OPTIONS.map((opt) => {
                    const active = writingMode === opt.value;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        aria-pressed={active}
                        onClick={() => void handleWritingModeChange(opt.value)}
                        className={`rounded-[var(--jy-radius-sm)] border p-3 text-left transition-colors cursor-pointer ${
                          active
                            ? "border-[var(--jy-accent-dark)] bg-[var(--jy-accent-soft)]"
                            : "border-[var(--jy-border-subtle)] bg-[var(--jy-bg)]/50 hover:border-[var(--jy-border)]"
                        }`}
                      >
                        <p className="text-xs font-semibold text-[var(--jy-text-primary)]">
                          {opt.label}
                        </p>
                        <p className="text-[11px] text-[var(--jy-text-secondary)] mt-0.5">
                          {opt.summary}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </section>

              <section className="jy-card p-5 flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-sm font-semibold">Keep running in system tray</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Closing this window hides JusYap to the tray instead of quitting the engine.
                  </p>
                </div>
                <label className="inline-flex items-center gap-2 text-xs font-medium cursor-pointer">
                  <input
                    type="checkbox"
                    checked={minimizeToTray}
                    onChange={(e) => void handleMinimizeToTrayToggle(e.target.checked)}
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                  <span>{minimizeToTray ? "On" : "Off"}</span>
                </label>
              </section>
            </div>
          )}

          {section === "appearance" && (
            <section className="jy-card p-5 space-y-4">
              <div>
                <h2 className="text-sm font-semibold">Theme</h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Soft Utility palette with equal design care for Light and Dark modes.
                </p>
              </div>
              <fieldset
                aria-label="Theme preference"
                className="inline-flex rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-bg)] p-1"
              >
                {THEME_OPTIONS.map((option) => {
                  const active = preference === option.value;
                  return (
                    <button
                      key={option.value}
                      type="button"
                      aria-pressed={active}
                      onClick={() => setPreference(option.value)}
                      className={`rounded-[var(--jy-radius-pill)] px-4 py-1.5 text-xs font-medium transition-colors cursor-pointer ${
                        active
                          ? "bg-[var(--jy-text-primary)] text-[var(--jy-surface)]"
                          : "text-[var(--jy-text-secondary)] hover:text-[var(--jy-text-primary)]"
                      }`}
                    >
                      {option.label}
                    </button>
                  );
                })}
              </fieldset>
            </section>
          )}

          {section === "about" && (
            <section className="jy-card p-5 space-y-3 text-xs">
              <div className="flex items-baseline justify-between">
                <span className="font-editorial italic text-xl text-[var(--jy-accent-dark)]">
                  JusYap
                </span>
                <span className="font-code text-[var(--jy-text-muted)]">
                  v{appInfo?.version ?? "0.1.0"}
                </span>
              </div>
              <dl className="divide-y divide-[var(--jy-border-subtle)]">
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">IPC Protocol</dt>
                  <dd className="font-code">v{appInfo?.ipc_protocol_version ?? IPC_PROTOCOL_VERSION}</dd>
                </div>
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">Runtime</dt>
                  <dd className="font-code">
                    {inTauri ? `${appInfo?.platform ?? "desktop"} / ${appInfo?.arch ?? "native"}` : "browser preview"}
                  </dd>
                </div>
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">License</dt>
                  <dd>Apache License 2.0</dd>
                </div>
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">Audio Retention</dt>
                  <dd>In-memory only (never saved)</dd>
                </div>
              </dl>
            </section>
          )}

          {section !== "general" && section !== "appearance" && section !== "about" && (
            <section className="jy-card p-5 space-y-3">
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-sm font-semibold">Scheduled for {NAV_ITEMS.find((i) => i.id === section)?.phase}</h2>
                <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-2.5 py-0.5 text-[10px] font-medium text-[var(--jy-text-muted)]">
                  Not wired yet
                </span>
              </div>
              <p className="text-xs text-[var(--jy-text-secondary)]">
                Controls are intentionally omitted here until their real native or Python backend is implemented. No placeholder buttons or mock data.
              </p>
              {section === "ai-models" && (
                <p className="font-code text-[11px] text-[var(--jy-text-secondary)] pt-1">
                  Provider order: {ENHANCEMENT_PROVIDER_ORDER.join(" → ")}
                </p>
              )}
              {section === "applications" && (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {DEFAULT_APP_WRITING_MODES.map(({ appName, mode }) => (
                    <span
                      key={appName}
                      className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2.5 py-0.5 text-[11px] text-[var(--jy-text-secondary)]"
                    >
                      <strong className="font-medium text-[var(--jy-text-primary)]">{appName}</strong> · {mode}
                    </span>
                  ))}
                </div>
              )}
            </section>
          )}
        </div>
      </main>
    </div>
  );
}
