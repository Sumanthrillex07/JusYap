import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Check, Copy, Mic, Play, RotateCcw } from "lucide-react";
import { DEMO_PRESETS } from "../data/content";
import { Waveform } from "./Waveform";

type DemoStage = "idle" | "listening" | "polishing" | "done";

export function InteractiveDemo() {
  const [selectedId, setSelectedId] = useState(DEMO_PRESETS[1].id);
  const [stage, setStage] = useState<DemoStage>("idle");
  const [typedWords, setTypedWords] = useState(0);
  const [copied, setCopied] = useState(false);
  const timers = useRef<number[]>([]);

  const preset = DEMO_PRESETS.find((p) => p.id === selectedId) ?? DEMO_PRESETS[0];
  const spokenWords = preset.spoken.split(" ");

  const clearAll = () => {
    timers.current.forEach((id) => window.clearTimeout(id));
    timers.current = [];
  };

  useEffect(() => () => clearAll(), []);

  const runDemo = (nextPreset = preset) => {
    clearAll();
    setCopied(false);
    setTypedWords(0);
    setStage("listening");

    const words = nextPreset.spoken.split(" ");
    words.forEach((_, idx) => {
      const id = window.setTimeout(() => {
        setTypedWords(idx + 1);
      }, 120 + idx * 85);
      timers.current.push(id);
    });

    const listenEnd = 180 + words.length * 85 + 260;
    timers.current.push(
      window.setTimeout(() => setStage("polishing"), listenEnd),
    );
    timers.current.push(
      window.setTimeout(() => setStage("done"), listenEnd + 760),
    );
  };

  const handleSelect = (id: string) => {
    const next = DEMO_PRESETS.find((p) => p.id === id);
    if (!next) return;
    setSelectedId(id);
    runDemo(next);
  };

  const handleCopy = async () => {
    try {
      await navigator.clipboard?.writeText(preset.output);
    } catch {
      // Ignore clipboard failures in restricted preview environments.
    }
    setCopied(true);
    timers.current.push(window.setTimeout(() => setCopied(false), 1800));
  };

  const visibleSpoken =
    stage === "idle"
      ? preset.spoken
      : stage === "listening"
        ? spokenWords.slice(0, typedWords).join(" ")
        : preset.spoken;

  return (
    <div className="space-y-6 min-w-0">
      {/* Mode selector tabs */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div
          role="tablist"
          aria-label="Choose a writing tone"
          className="flex flex-wrap gap-2"
        >
          {DEMO_PRESETS.map((p) => {
            const active = p.id === selectedId;
            return (
              <button
                key={p.id}
                role="tab"
                type="button"
                aria-selected={active}
                onClick={() => handleSelect(p.id)}
                className={`rounded-full px-3.5 sm:px-4 py-2 text-xs sm:text-sm font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-[#171717] text-[#F8F7F2]"
                    : "bg-[#FFFFFF] text-[#666660] border border-[#E4E1D7] hover:text-[#171717] hover:border-[#171717]/30"
                }`}
              >
                {p.mode}
                <span className={`ml-1.5 text-xs ${active ? "text-[#D9CCFF]" : "text-[#858585]"}`}>
                  {p.app}
                </span>
              </button>
            );
          })}
        </div>

        <span className="inline-flex items-center gap-2 text-xs font-medium uppercase tracking-[0.12em] text-[#858585]">
          <span className="h-2 w-2 rounded-full bg-[#A78BFA]" />
          Interactive preview
        </span>
      </div>

      {/* Product window */}
      <div className="rounded-[24px] border border-[#E4E1D7] bg-[#FFFFFF] shadow-[0_24px_60px_-30px_rgba(23,23,23,0.16)] overflow-hidden">
        {/* Top bar */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#EFECE4] bg-[#F8F7F2]/80 px-4 sm:px-6 py-3.5 sm:py-4">
          <div className="flex min-w-0 items-center gap-3">
            <span className="inline-flex shrink-0 items-center gap-1.5" aria-hidden="true">
              <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
              <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
              <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
            </span>
            <span className="text-xs font-medium text-[#666660]">
              Writing in <strong className="text-[#171717]">{preset.app}</strong> · {preset.mode} tone
            </span>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => runDemo()}
              className="inline-flex items-center gap-2 rounded-full bg-[#A78BFA] px-4 py-1.5 text-xs font-semibold text-[#171717] hover:bg-[#9775fa] transition-colors cursor-pointer"
            >
              {stage === "idle" || stage === "done" ? (
                <>
                  {stage === "done" ? <RotateCcw className="h-3.5 w-3.5" /> : <Play className="h-3.5 w-3.5 fill-current" />}
                  {stage === "done" ? "Replay preview" : "Play preview"}
                </>
              ) : (
                <>
                  <Mic className="h-3.5 w-3.5" />
                  {stage === "listening" ? "Listening…" : "Polishing…"}
                </>
              )}
            </button>
          </div>
        </div>

        {/* Two-column spoken -> output */}
        <div className="grid md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[#EFECE4]">
          {/* Left: You speak */}
          <div className="min-w-0 p-5 sm:p-7 md:p-9 space-y-5 bg-[#FDFCF8]">
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.12em] text-[#858585]">
                <Mic className="h-3.5 w-3.5 text-[#7C5CE6]" />
                You say
              </span>
              <Waveform
                active={stage === "listening"}
                bars={10}
                tone="lavender"
                className="h-5"
              />
            </div>

            <p className="text-base sm:text-lg md:text-[21px] leading-relaxed text-[#555550] min-h-[88px] sm:min-h-[96px] break-words">
              “{visibleSpoken || "…"}”
              {stage === "listening" ? (
                <span className="inline-block w-[2px] h-5 bg-[#A78BFA] ml-1 align-middle animate-pulse" />
              ) : null}
            </p>

            <p className="text-xs text-[#858585]">
              Speak naturally — pauses and filler words are totally fine.
            </p>
          </div>

          {/* Right: JusYap writes */}
          <div className="min-w-0 p-5 sm:p-7 md:p-9 space-y-5 bg-[#FFFFFF] flex flex-col justify-between">
            <div className="space-y-5">
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.12em] text-[#7C5CE6]">
                  <span className="h-2 w-2 rounded-full bg-[#A78BFA]" />
                  JusYap writes
                </span>
                <span className="rounded-full bg-[#D9CCFF]/60 px-2.5 py-0.5 text-[11px] font-medium text-[#171717]">
                  {preset.mode}
                </span>
              </div>

              <div className="min-h-[96px]">
                <AnimatePresence mode="wait">
                  {stage === "listening" ? (
                    <motion.p
                      key="wait-listen"
                      initial={{ opacity: 0, y: 4 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, y: -4 }}
                      className="text-base text-[#858585] italic"
                    >
                      Waiting for you to finish yapping…
                    </motion.p>
                  ) : stage === "polishing" ? (
                    <motion.p
                      key="wait-polish"
                      initial={{ opacity: 0, y: 4 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, y: -4 }}
                      className="text-base text-[#7C5CE6] font-medium"
                    >
                      Cleaning up wording &amp; matching {preset.app} tone…
                    </motion.p>
                  ) : (
                    <motion.p
                      key={`out-${preset.id}`}
                      initial={{ opacity: 0, y: 6 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0 }}
                      transition={{ duration: 0.28 }}
                      className="font-display text-xl md:text-[23px] font-semibold leading-snug tracking-[-0.02em] text-[#171717]"
                    >
                      {preset.output}
                    </motion.p>
                  )}
                </AnimatePresence>
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 pt-4 border-t border-[#EFECE4]">
              <p className="text-xs text-[#666660]">{preset.toneNote}</p>
              <button
                type="button"
                onClick={() => void handleCopy()}
                className="inline-flex items-center gap-1.5 rounded-full border border-[#E4E1D7] bg-[#F8F7F2] px-3.5 py-1.5 text-xs font-medium text-[#171717] hover:border-[#171717] transition-colors cursor-pointer"
              >
                {copied ? <Check className="h-3.5 w-3.5 text-[#7C5CE6]" /> : <Copy className="h-3.5 w-3.5" />}
                {copied ? "Copied" : "Copy sample"}
              </button>
            </div>
          </div>
        </div>
      </div>

      <p className="text-center text-xs text-[#858585]">
        Simulated preview using sample sentences. Download the desktop app to try real voice-to-text anywhere on your computer.
      </p>
    </div>
  );
}
