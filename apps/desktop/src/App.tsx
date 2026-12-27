import {
  DEFAULT_APP_WRITING_MODES,
  ENHANCEMENT_PROVIDER_ORDER,
  IPC_PROTOCOL_VERSION,
  type ThemePreference,
} from "@shared/contracts/ipc";
import { useTheme } from "./hooks/useTheme";

const THEME_OPTIONS: ReadonlyArray<{ value: ThemePreference; label: string }> = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "System" },
];

const PHASE_ZERO_ITEMS: ReadonlyArray<{
  label: string;
  state: "ready" | "blocked";
  detail: string;
}> = [
  {
    label: "Monorepo & Apache 2.0 License",
    state: "ready",
    detail: "Workspace structure, .gitignore, docs, and CI workflow configured.",
  },
  {
    label: "IPC Protocol v" + IPC_PROTOCOL_VERSION,
    state: "ready",
    detail: "Shared JSON schemas, TypeScript contracts, and Python stdio server verified.",
  },
  {
    label: "Soft Utility Design System",
    state: "ready",
    detail: "Warm beige light/dark tokens, Plus Jakarta Sans & Instrument Serif typography.",
  },
  {
    label: "Native Tauri / Rust Compilation",
    state: "blocked",
    detail: "Scaffolded in src-tauri/; awaiting local rustup and MSVC Build Tools install.",
  },
];

const SWATCHES: ReadonlyArray<{ name: string; variable: string }> = [
  { name: "Background", variable: "--jy-bg" },
  { name: "Surface", variable: "--jy-surface" },
  { name: "Secondary", variable: "--jy-secondary" },
  { name: "Border", variable: "--jy-border" },
  { name: "Accent", variable: "--jy-accent" },
  { name: "Accent Dark", variable: "--jy-accent-dark" },
];

export function App() {
  const { preference, resolvedTheme, setPreference } = useTheme();

  return (
    <div className="min-h-full px-6 py-10 sm:px-10">
      <div className="mx-auto max-w-4xl space-y-8">
        <header className="flex flex-col gap-6 sm:flex-row sm:items-end sm:justify-between border-b border-[var(--jy-border-subtle)] pb-6">
          <div className="space-y-1.5">
            <div className="flex items-center gap-2.5">
              <span
                aria-hidden="true"
                className="inline-flex h-7 w-7 items-center justify-center rounded-[var(--jy-radius-sm)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] text-[var(--jy-accent-dark)] font-semibold text-xs"
              >
                JY
              </span>
              <span className="text-xs font-medium uppercase tracking-[0.12em] text-[var(--jy-text-muted)]">
                Phase 0 · Foundation
              </span>
            </div>
            <h1 className="text-3xl font-semibold tracking-tight text-[var(--jy-text-primary)]">
              JusYap{" "}
              <span className="font-editorial italic font-normal text-[var(--jy-accent-dark)]">
                workspace
              </span>
            </h1>
            <p className="text-sm text-[var(--jy-text-secondary)]">
              Speak naturally. Write effortlessly. Local-first voice utility foundation.
            </p>
          </div>

          <fieldset
            aria-label="Theme preference"
            className="inline-flex rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-surface)] p-1 self-start sm:self-auto"
          >
            {THEME_OPTIONS.map((option) => {
              const active = preference === option.value;
              return (
                <button
                  key={option.value}
                  type="button"
                  aria-pressed={active}
                  onClick={() => setPreference(option.value)}
                  className={`rounded-[var(--jy-radius-pill)] px-3.5 py-1.5 text-xs font-medium transition-colors cursor-pointer ${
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
        </header>

        <main className="space-y-6">
          <section className="jy-card p-6 space-y-4" aria-labelledby="foundation-heading">
            <div className="flex flex-wrap items-baseline justify-between gap-2">
              <h2
                id="foundation-heading"
                className="text-base font-semibold text-[var(--jy-text-primary)]"
              >
                Foundation Status
              </h2>
              <span className="font-code text-xs text-[var(--jy-text-muted)]">
                theme: {resolvedTheme} · ipc: v{IPC_PROTOCOL_VERSION}
              </span>
            </div>

            <ul className="divide-y divide-[var(--jy-border-subtle)]">
              {PHASE_ZERO_ITEMS.map((item) => (
                <li key={item.label} className="flex items-start justify-between gap-4 py-3 first:pt-1 last:pb-0">
                  <div className="space-y-0.5">
                    <p className="text-sm font-medium text-[var(--jy-text-primary)]">
                      {item.label}
                    </p>
                    <p className="text-xs text-[var(--jy-text-secondary)]">{item.detail}</p>
                  </div>
                  <span
                    className={`shrink-0 rounded-[var(--jy-radius-pill)] px-2.5 py-0.5 text-[11px] font-medium border ${
                      item.state === "ready"
                        ? "border-[var(--jy-status-success)]/30 text-[var(--jy-status-success)] bg-[var(--jy-status-success)]/10"
                        : "border-[var(--jy-status-warning)]/35 text-[var(--jy-status-warning)] bg-[var(--jy-status-warning)]/10"
                    }`}
                  >
                    {item.state === "ready" ? "Ready" : "Toolchain Needed"}
                  </span>
                </li>
              ))}
            </ul>
          </section>

          <div className="grid gap-6 md:grid-cols-2">
            <section className="jy-card p-6 space-y-4" aria-labelledby="tokens-heading">
              <h2 id="tokens-heading" className="text-base font-semibold text-[var(--jy-text-primary)]">
                Soft Utility Palette
              </h2>
              <div className="grid grid-cols-3 gap-3">
                {SWATCHES.map((swatch) => (
                  <div key={swatch.name} className="space-y-1.5">
                    <div
                      className="h-11 w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)]"
                      style={{ backgroundColor: `var(${swatch.variable})` }}
                    />
                    <p className="text-[11px] font-medium text-[var(--jy-text-secondary)]">
                      {swatch.name}
                    </p>
                  </div>
                ))}
              </div>
            </section>

            <section className="jy-card p-6 space-y-4" aria-labelledby="defaults-heading">
              <h2 id="defaults-heading" className="text-base font-semibold text-[var(--jy-text-primary)]">
                Planned Defaults
              </h2>
              <div className="space-y-3">
                <div>
                  <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--jy-text-muted)] mb-1.5">
                    App Writing Modes
                  </p>
                  <div className="flex flex-wrap gap-1.5">
                    {DEFAULT_APP_WRITING_MODES.map(({ appName, mode }) => (
                      <span
                        key={appName}
                        className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-secondary)]/55 px-2.5 py-0.5 text-[11px] text-[var(--jy-text-secondary)]"
                      >
                        <strong className="font-medium text-[var(--jy-text-primary)]">
                          {appName}
                        </strong>{" "}
                        · {mode}
                      </span>
                    ))}
                  </div>
                </div>
                <div>
                  <p className="text-[11px] font-medium uppercase tracking-[0.08em] text-[var(--jy-text-muted)] mb-1">
                    AI Provider Order
                  </p>
                  <p className="font-code text-[11px] text-[var(--jy-text-secondary)]">
                    {ENHANCEMENT_PROVIDER_ORDER.join(" → ")}
                  </p>
                </div>
              </div>
            </section>
          </div>
        </main>

        <footer className="text-xs text-[var(--jy-text-muted)] flex flex-wrap items-center justify-between gap-2 pt-2">
          <span>
            No fake audio capture, mock waveforms, or placeholder controls are wired in Phase 0.
          </span>
          <span>Apache-2.0 · Local-first</span>
        </footer>
      </div>
    </div>
  );
}
