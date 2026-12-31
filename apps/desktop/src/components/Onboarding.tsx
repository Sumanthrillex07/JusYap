import { useState } from "react";
import { JusYapLogo } from "./BrandMark";

interface OnboardingProps {
  onComplete: () => void;
  onCancel: () => void;
}

const STEPS: ReadonlyArray<{ title: string; subtitle: string; body: string }> = [
  {
    title: "Welcome to jusyap",
    subtitle: "Just yap. We'll handle the typing.",
    body: "Your thoughts move faster than your fingers. Speak naturally and watch your words turn into clean, ready-to-send text right where you type — no accounts, no subscriptions, and audio stays in memory only.",
  },
  {
    title: "Language configuration",
    subtitle: "Spoken and output languages stay separate.",
    body: "You can dictate in Hindi, English, Telugu, or switch mid-sentence and still request clean English or native-language output.",
  },
  {
    title: "Microphone permission",
    subtitle: "Required for live voice capture.",
    body: "When recording starts, Windows or macOS will request microphone permission. Audio is never saved permanently to disk.",
  },
  {
    title: "Microphone selection",
    subtitle: "Pick your preferred input device anytime.",
    body: "JusYap starts with your system default microphone and filters duplicate host APIs on Windows to keep the device list clean.",
  },
  {
    title: "Transcription provider",
    subtitle: "Cloud by default — local whenever you want.",
    body: "JusYap defaults to fast cloud transcription (Groq Whisper / OpenAI Whisper with your own API key). Switch to TinyASR or whisper.cpp anytime for offline on-device privacy — no API key required.",
  },
  {
    title: "Model or cloud setup",
    subtitle: "No large downloads without your consent.",
    body: "Open Settings → Transcription to inspect your hardware RAM recommendation (e.g., Small int8) and download models only when ready.",
  },
  {
    title: "AI enhancement (your API key)",
    subtitle: "Six pluggable providers in one place.",
    body: "Use Groq, OpenAI, Google Gemini, Anthropic Claude, local Ollama, or any OpenAI-compatible endpoint. API keys live strictly in OS secure storage.",
  },
  {
    title: "Keyboard shortcuts",
    subtitle: "Toggle-to-speak or hold-to-speak.",
    body: "Default shortcut is Ctrl+Shift+Space (Cmd+Shift+Space on macOS). Customize it or switch between toggle and hold modes anytime.",
  },
  {
    title: "End-to-end test dictation",
    subtitle: "Verify your full flow in a real app.",
    body: "Focus any text box (Notepad, VS Code, browser), press your shortcut, speak a sentence, stop recording, and confirm the polished text appears.",
  },
  {
    title: "You're ready",
    subtitle: "Press. Speak. Release.",
    body: "JusYap stays quietly in your system tray until you call it. You can reopen this guide anytime from General settings.",
  },
];

export function Onboarding({ onComplete, onCancel }: OnboardingProps) {
  const [stepIndex, setStepIndex] = useState(0);
  const step = STEPS[stepIndex];
  const isFirst = stepIndex === 0;
  const isLast = stepIndex === STEPS.length - 1;
  const progressPct = Math.round(((stepIndex + 1) / STEPS.length) * 100);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="onboarding-title"
      className="min-h-full flex items-center justify-center bg-[var(--jy-bg)] px-6 py-10 text-[var(--jy-text-primary)]"
    >
      <div className="jy-card w-full max-w-lg p-7 space-y-6">
        <div className="space-y-2">
          <div className="flex items-center justify-between text-[11px] text-[var(--jy-text-muted)]">
            <span className="font-code">
              Step {stepIndex + 1} of {STEPS.length}
            </span>
            <button
              type="button"
              onClick={onCancel}
              className="hover:text-[var(--jy-text-primary)] cursor-pointer"
            >
              Skip for now
            </button>
          </div>
          <div className="h-1.5 w-full rounded-full bg-[var(--jy-secondary)] overflow-hidden">
            <div
              className="h-full bg-[var(--jy-accent-dark)] transition-all"
              style={{ width: `${progressPct}%` }}
            />
          </div>
        </div>

        <div className="space-y-2">
          {isFirst ? (
            <div className="pb-1">
              <JusYapLogo inverted={document.documentElement.getAttribute("data-theme") === "dark"} />
            </div>
          ) : null}
          <h1 id="onboarding-title" className="font-display text-xl font-bold tracking-[-0.03em]">
            {step.title}
          </h1>
          <p className="font-display text-sm font-medium text-[var(--jy-accent-dark)]">
            {step.subtitle}
          </p>
          <p className="text-sm text-[var(--jy-text-secondary)] leading-relaxed pt-1">
            {step.body}
          </p>
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-[var(--jy-border-subtle)]">
          <button
            type="button"
            disabled={isFirst}
            onClick={() => setStepIndex((i) => Math.max(0, i - 1))}
            className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-4 py-1.5 text-xs font-medium disabled:opacity-40 cursor-pointer"
          >
            Back
          </button>

          {isLast ? (
            <button
              type="button"
              onClick={onComplete}
              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-5 py-1.5 text-xs font-medium cursor-pointer"
            >
              Finish Setup
            </button>
          ) : (
            <button
              type="button"
              onClick={() => setStepIndex((i) => Math.min(STEPS.length - 1, i + 1))}
              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-5 py-1.5 text-xs font-medium cursor-pointer"
            >
              Next
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
