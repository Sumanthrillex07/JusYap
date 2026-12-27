import { motion } from "framer-motion";

interface WaveformProps {
  active?: boolean;
  bars?: number;
  tone?: "dark" | "lavender" | "light";
  className?: string;
}

const PATTERN = [0.35, 0.72, 0.5, 0.96, 0.64, 0.85, 0.42, 0.9, 0.58, 0.76, 0.38, 0.82];

export function Waveform({
  active = true,
  bars = 12,
  tone = "lavender",
  className = "h-7",
}: WaveformProps) {
  const color =
    tone === "dark"
      ? "bg-[#171717]"
      : tone === "light"
        ? "bg-[#F8F7F2]"
        : "bg-[#A78BFA]";

  return (
    <div
      aria-hidden="true"
      className={`inline-flex items-center gap-[3.5px] ${className}`}
    >
      {Array.from({ length: bars }, (_, idx) => {
        const peak = PATTERN[idx % PATTERN.length];
        return (
          <motion.span
            key={idx}
            className={`w-[3px] rounded-full ${color}`}
            animate={
              active
                ? {
                    height: ["24%", `${Math.round(peak * 100)}%`, "30%", `${Math.round(Math.max(0.32, peak * 0.75) * 100)}%`, "24%"],
                  }
                : { height: "22%" }
            }
            transition={
              active
                ? {
                    duration: 1.15 + (idx % 4) * 0.14,
                    repeat: Infinity,
                    ease: "easeInOut",
                    delay: idx * 0.05,
                  }
                : { duration: 0.2 }
            }
            style={{ height: "24%" }}
          />
        );
      })}
    </div>
  );
}
