import type { AnimationLevel } from "@shared/contracts/ipc";

interface RealWaveformProps {
  /** Normalized real audio RMS samples [0.0, 1.0] from Python capture. */
  samples: readonly number[];
  style?: "bars" | "dots";
  animationLevel: AnimationLevel;
  reducedMotion: boolean;
}

/**
 * Displays ONLY real microphone input levels. When no audio is present,
 * elements rest flat at minimum height — zero fake oscillating waveforms.
 */
export function RealWaveform({
  samples,
  style = "bars",
  animationLevel,
  reducedMotion,
}: RealWaveformProps) {
  const transitionMs = reducedMotion
    ? 0
    : animationLevel === "subtle"
      ? 160
      : animationLevel === "expressive"
        ? 75
        : 110;

  return (
    <div
      role="img"
      aria-label="Real-time microphone input waveform"
      className="flex items-center justify-end gap-[3px] h-6 min-w-0 w-full overflow-hidden"
    >
      {samples.map((raw, idx) => {
        const clamped = Math.max(0, Math.min(1, Number.isFinite(raw) ? raw : 0));
        // Boost quiet speech slightly so normal speaking volume reads clearly.
        const visual = Math.min(1, Math.pow(clamped, 0.72) * 1.45);
        const heightPct = Math.round(14 + visual * 86);
        const isActive = clamped > 0.015;

        if (style === "dots") {
          const sizePx = Math.round(3 + visual * 4);
          return (
            <span
              key={idx}
              data-testid={`wave-sample-${idx}`}
              style={{
                width: `${sizePx}px`,
                height: `${sizePx}px`,
                transition: `all ${transitionMs}ms ease-out`,
                backgroundColor: isActive ? "var(--jy-accent-dark)" : "var(--jy-border)",
              }}
              className="rounded-full shrink-0"
            />
          );
        }

        return (
          <span
            key={idx}
            data-testid={`wave-sample-${idx}`}
            style={{
              height: `${heightPct}%`,
              transition: `height ${transitionMs}ms ease-out, background-color ${transitionMs}ms ease-out`,
              backgroundColor: isActive ? "var(--jy-accent-dark)" : "var(--jy-border)",
            }}
            className="w-[3px] rounded-full shrink-0"
          />
        );
      })}
    </div>
  );
}
