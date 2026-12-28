import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import {
  Check,
  Copy,
  CornerDownLeft,
  Mic,
  RotateCcw,
  ShieldCheck,
  Sparkles,
} from "lucide-react";
import { TRANSFORM_PRESETS } from "../data/content";
import { Waveform } from "./Waveform";

type TransformStage = "ready" | "listening" | "transforming" | "replaced";

export function TransformShowcase() {
  const [selectedId, setSelectedId] = useState(TRANSFORM_PRESETS[0].id);
  const [stage, setStage] = useState<TransformStage>("ready");
  const [viewTab, setViewTab] = useState<"result" | "original">("result");
  const [typedWords, setTypedWords] = useState(0);
  const [copied, setCopied] = useState(false);
  const timers = useRef<number[]>([]);

  const preset =
    TRANSFORM_PRESETS.find((p) => p.id === selectedId) ?? TRANSFORM_PRESETS[0];
  const instructionWords = preset.instruction.split(" ");

  const clearAll = () => {
    timers.current.forEach((id) => window.clearTimeout(id));
    timers.current = [];
  };

  useEffect(() => () => clearAll(), []);

  const runPreview = (nextPreset = preset) => {
    clearAll();
    setCopied(false);
    setViewTab("result");
    setTypedWords(0);
    setStage("listening");

    const words = nextPreset.instruction.split(" ");
    words.forEach((_, idx) => {
      timers.current.push(
        window.setTimeout(() => {
          setTypedWords(idx + 1);
        }, 120 + idx * 115),
      );
    });

    const listenEnd = 180 + words.length * 115 + 260;
    timers.current.push(
      window.setTimeout(() => setStage("transforming"), listenEnd),
    );
    timers.current.push(
      window.setTimeout(() => setStage("ready"), listenEnd + 780),
    );
  };

  const handleSelect = (id: string) => {
    const next = TRANSFORM_PRESETS.find((p) => p.id === id);
    if (!next) return;
    setSelectedId(id);
    runPreview(next);
  };

  const handleReplace = () => {
    clearAll();
    setViewTab("result");
    setStage("replaced");
  };

  const handleCopy = async () => {
    try {
      await navigator.clipboard?.writeText(preset.transformed);
    } catch {
      // Ignore clipboard failures in restricted preview environments.
    }
    setCopied(true);
    timers.current.push(window.setTimeout(() => setCopied(false), 1800));
  };

  const visibleInstruction =
    stage === "listening"
      ? instructionWords.slice(0, typedWords).join(" ")
      : preset.instruction;

  const statusText =
    stage === "listening"
      ? "Listening for instruction…"
      : stage === "transforming"
        ? "Transforming text…"
        : stage === "replaced"
          ? `Replaced in ${preset.app}`
          : "Review before replacing";

  return (
    <div className="space-y-6 min-w-0">
      {/* Instruction preset tabs */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div
          role="tablist"
          aria-label="Choose a voice transformation example"
          className="flex flex-wrap gap-2"
        >
          {TRANSFORM_PRESETS.map((p) => {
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
                {p.label}
                <span
                  className={`ml-1.5 text-xs ${
                    active ? "text-[#D9CCFF]" : "text-[#858585]"
                  }`}
                >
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

      {/* Asymmetric editor + floating Transform popup composition */}
      <div className="grid gap-6 lg:grid-cols-12 lg:items-stretch">
        {/* Left: Simulated active app with highlighted selection */}
        <div className="min-w-0 lg:col-span-6 rounded-[24px] border border-[#E4E1D7] bg-[#FFFFFF] overflow-hidden flex flex-col justify-between shadow-[0_20px_50px_-34px_rgba(23,23,23,0.14)]">
          <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-2 border-b border-[#EFECE4] bg-[#F8F7F2]/80 px-4 sm:px-5 py-3.5">
            <div className="flex min-w-0 items-center gap-2.5">
              <span className="inline-flex shrink-0 items-center gap-1.5" aria-hidden="true">
                <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
                <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
                <span className="h-2.5 w-2.5 rounded-full bg-[#DDD9CE]" />
              </span>
              <span className="truncate text-xs font-medium text-[#171717]">
                {preset.app}
              </span>
              <span className="truncate text-xs text-[#858585]">· {preset.context}</span>
            </div>

            <span className="inline-flex shrink-0 whitespace-nowrap items-center gap-1 rounded-md border border-[#E4E1D7] bg-[#FFFFFF] px-2 py-0.5 font-mono text-[10px] font-medium text-[#666660]">
              Ctrl + Alt + T
            </span>
          </div>

          <div className="p-5 sm:p-6 md:p-8 flex-1 flex flex-col justify-center space-y-4">
            <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-[#858585]">
              {stage === "replaced" ? "Updated in place" : "Selected text"}
            </p>

            <AnimatePresence mode="wait">
              <motion.div
                key={`${preset.id}-${stage === "replaced" ? "after" : "before"}`}
                initial={{ opacity: 0.4, y: 4 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0.4, y: -4 }}
                transition={{ duration: 0.25 }}
                className="text-[16px] sm:text-[17px] leading-[1.65] text-[#52524D] break-words"
              >
                {preset.beforeText ? (
                  <span className={stage === "replaced" && preset.transformed.includes("\n") ? "block mb-2" : ""}>
                    {preset.beforeText}{" "}
                  </span>
                ) : null}
                <span
                  className={`rounded-md px-1.5 py-0.5 transition-colors whitespace-pre-line break-words ${
                    stage === "replaced" && preset.transformed.includes("\n")
                      ? "inline-block max-w-full bg-[#E6F4EC] text-[#171717] font-medium px-2.5 py-1.5"
                      : stage === "replaced"
                        ? "bg-[#E6F4EC] text-[#171717] font-medium box-decoration-clone"
                        : "bg-[#D9CCFF]/80 text-[#171717] box-decoration-clone"
                  }`}
                >
                  {stage === "replaced" ? preset.transformed : preset.original}
                </span>
                {preset.afterText ? <span> {preset.afterText}</span> : null}
              </motion.div>
            </AnimatePresence>
          </div>

          <div className="border-t border-[#EFECE4] bg-[#FDFCF8] px-4 sm:px-6 py-3.5 flex flex-wrap items-center justify-between gap-2 sm:gap-3 text-xs text-[#666660]">
            <span className="inline-flex items-center gap-1.5 min-w-0">
              <ShieldCheck className="h-3.5 w-3.5 shrink-0 text-[#7C5CE6]" />
              <span>
                {stage === "replaced"
                  ? "Swapped right where your selection was."
                  : "Your original text stays untouched until you approve."}
              </span>
            </span>
            {stage === "replaced" ? (
              <button
                type="button"
                onClick={() => runPreview()}
                className="font-semibold text-[#7C5CE6] hover:text-[#171717] transition-colors cursor-pointer shrink-0"
              >
                Replay
              </button>
            ) : null}
          </div>
        </div>

        {/* Right: Floating JusYap Transform popup */}
        <div className="min-w-0 lg:col-span-6 rounded-[24px] border border-[#D9CCFF] bg-[#FFFFFF] p-5 sm:p-6 md:p-7 shadow-[0_28px_64px_-32px_rgba(124,92,230,0.28)] flex flex-col justify-between gap-5">
          {/* Popup header */}
          <div className="flex flex-wrap items-center justify-between gap-2.5">
            <div className="flex min-w-0 items-center gap-2.5">
              <span
                className={`h-2.5 w-2.5 shrink-0 rounded-full transition-colors ${
                  stage === "replaced"
                    ? "bg-[#2E7D55]"
                    : stage === "listening" || stage === "transforming"
                      ? "bg-[#7C5CE6] animate-pulse"
                      : "bg-[#A78BFA]"
                }`}
              />
              <span className="font-display text-sm font-bold tracking-[-0.02em] text-[#171717]">
                {statusText}
              </span>
            </div>

            <span className="shrink-0 rounded-full bg-[#F8F7F2] border border-[#E4E1D7] px-2.5 py-0.5 text-[11px] font-medium text-[#666660]">
              Transform
            </span>
          </div>

          {/* Spoken instruction bar */}
          <div className="flex items-center gap-3 sm:gap-3.5 rounded-2xl bg-[#171717] px-3.5 sm:px-4 py-3 sm:py-3.5 text-[#F8F7F2]">
            <span className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[#A78BFA]/20">
              <Mic className="h-4 w-4 text-[#D9CCFF]" />
            </span>
            <div className="min-w-0 flex-1">
              <p className="text-[10px] font-semibold uppercase tracking-[0.12em] text-[#A78BFA]">
                You say
              </p>
              <p className="text-sm font-medium leading-snug text-[#F8F7F2] break-words">
                “{visibleInstruction || "…"}”
                {stage === "listening" ? (
                  <span className="inline-block w-[2px] h-3.5 bg-[#A78BFA] ml-1 align-middle animate-pulse" />
                ) : null}
              </p>
            </div>
            <div className="hidden sm:inline-flex shrink-0">
              <Waveform
                active={stage === "listening"}
                bars={8}
                tone="lavender"
                className="h-5"
              />
            </div>
          </div>

          {/* Result / Original toggle */}
          <div className="flex-1 flex flex-col gap-3">
            <div className="flex items-center justify-between gap-2">
              <div
                role="tablist"
                aria-label="Compare transformed result and original text"
                className="inline-flex rounded-full bg-[#F0EEE6] p-1"
              >
                <button
                  role="tab"
                  type="button"
                  aria-selected={viewTab === "result"}
                  onClick={() => setViewTab("result")}
                  className={`rounded-full px-3.5 py-1 text-xs font-semibold transition-colors cursor-pointer ${
                    viewTab === "result"
                      ? "bg-[#FFFFFF] text-[#171717] shadow-xs"
                      : "text-[#666660] hover:text-[#171717]"
                  }`}
                >
                  Result
                </button>
                <button
                  role="tab"
                  type="button"
                  aria-selected={viewTab === "original"}
                  onClick={() => setViewTab("original")}
                  className={`rounded-full px-3.5 py-1 text-xs font-semibold transition-colors cursor-pointer ${
                    viewTab === "original"
                      ? "bg-[#FFFFFF] text-[#171717] shadow-xs"
                      : "text-[#666660] hover:text-[#171717]"
                  }`}
                >
                  Original
                </button>
              </div>

              <span className="text-[11px] text-[#858585] hidden sm:inline">
                {preset.note}
              </span>
            </div>

            <div className="flex-1 min-h-[120px] rounded-2xl border border-[#EFECE4] bg-[#FDFCF8] p-4 sm:p-5 flex items-center">
              <AnimatePresence mode="wait">
                {stage === "listening" ? (
                  <motion.p
                    key="listen-wait"
                    initial={{ opacity: 0, y: 4 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -4 }}
                    className="text-sm text-[#858585] italic"
                  >
                    Say any instruction — no buttons to pick from.
                  </motion.p>
                ) : stage === "transforming" ? (
                  <motion.p
                    key="transform-wait"
                    initial={{ opacity: 0, y: 4 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -4 }}
                    className="inline-flex items-center gap-2 text-sm font-medium text-[#7C5CE6]"
                  >
                    <Sparkles className="h-4 w-4 animate-pulse" />
                    Rewriting while keeping your meaning…
                  </motion.p>
                ) : (
                  <motion.p
                    key={`${preset.id}-${viewTab}`}
                    initial={{ opacity: 0, y: 5 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: -3 }}
                    transition={{ duration: 0.22 }}
                    className={`whitespace-pre-line leading-relaxed ${
                      viewTab === "result"
                        ? "font-display text-[17px] sm:text-[18px] font-semibold tracking-[-0.015em] text-[#171717]"
                        : "text-[15px] text-[#666660]"
                    }`}
                  >
                    {viewTab === "result" ? preset.transformed : preset.original}
                  </motion.p>
                )}
              </AnimatePresence>
            </div>
          </div>

          {/* Popup actions */}
          <div className="flex flex-wrap items-center gap-2.5 pt-1">
            <button
              type="button"
              onClick={handleReplace}
              disabled={stage === "listening" || stage === "transforming"}
              className={`inline-flex items-center gap-1.5 rounded-full px-5 py-2.5 text-xs font-semibold transition-colors cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
                stage === "replaced"
                  ? "bg-[#2E7D55] text-[#FFFFFF]"
                  : "bg-[#171717] text-[#F8F7F2] hover:bg-[#7C5CE6]"
              }`}
            >
              {stage === "replaced" ? (
                <>
                  <Check className="h-3.5 w-3.5" />
                  Replaced
                </>
              ) : (
                <>
                  <CornerDownLeft className="h-3.5 w-3.5" />
                  Replace
                </>
              )}
            </button>

            <button
              type="button"
              onClick={() => void handleCopy()}
              className="inline-flex items-center gap-1.5 rounded-full border border-[#E4E1D7] bg-[#F8F7F2] px-4 py-2.5 text-xs font-semibold text-[#171717] hover:border-[#171717] transition-colors cursor-pointer"
            >
              {copied ? (
                <Check className="h-3.5 w-3.5 text-[#7C5CE6]" />
              ) : (
                <Copy className="h-3.5 w-3.5" />
              )}
              {copied ? "Copied" : "Copy"}
            </button>

            <button
              type="button"
              onClick={() => runPreview()}
              className="inline-flex items-center gap-1.5 rounded-full border border-[#E4E1D7] bg-[#FFFFFF] px-4 py-2.5 text-xs font-medium text-[#666660] hover:text-[#171717] hover:border-[#171717]/40 transition-colors cursor-pointer sm:ml-auto"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Try again
            </button>
          </div>
        </div>
      </div>

      {/* Honest trust & simulation note */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 text-xs text-[#858585]">
        <p className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span className="font-medium text-[#52524D]">Review before replacing</span>
          <span>·</span>
          <span>Original stays safe</span>
          <span>·</span>
          <span>Never saved to history</span>
        </p>
        <p>Simulated preview using sample text. Live on Windows with Ctrl + Alt + T.</p>
      </div>
    </div>
  );
}
