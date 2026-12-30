import { useState } from "react";
import { AnimatePresence, MotionConfig, motion } from "framer-motion";
import {
  ArrowDownRight,
  ArrowUpRight,
  Download,
  Menu,
  Mic,
  Sparkles,
  X,
} from "lucide-react";
import { JusYapLogo } from "./components/BrandMark";
import { Waveform } from "./components/Waveform";
import { InteractiveDemo } from "./components/InteractiveDemo";
import { TransformShowcase } from "./components/TransformShowcase";
import { FaqAccordion } from "./components/FaqAccordion";
import { ENGINE_OPTIONS, FEATURES, LINKS, USE_CASES } from "./data/content";

const NAV_LINKS = [
  { href: "#product", label: "Product" },
  { href: "#transform", label: "Transform" },
  { href: "#how-it-works", label: "How it works" },
  { href: "#features", label: "Features" },
  { href: "#faq", label: "FAQ" },
] as const;

const reveal = {
  initial: { opacity: 0, y: 20 },
  whileInView: { opacity: 1, y: 0 },
  viewport: { once: true, amount: 0.2 },
  transition: { duration: 0.55, ease: [0.22, 1, 0.36, 1] as const },
};

export function App() {
  const [menuOpen, setMenuOpen] = useState(false);

  return (
    <MotionConfig reducedMotion="user">
      <div className="min-h-screen bg-[#F8F7F2] text-[#171717]">
        {/* SECTION 1: Sticky minimal navigation */}
        <header className="sticky top-0 z-50 border-b border-[#E4E1D7]/75 bg-[#F8F7F2]/92 backdrop-blur-md">
          <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-5 sm:px-6 py-4">
            <a href="#top" aria-label="jusyap home" className="shrink-0">
              <JusYapLogo />
            </a>

            <nav aria-label="Primary navigation" className="hidden lg:flex items-center gap-6 xl:gap-8">
              {NAV_LINKS.map((link) => (
                <a
                  key={link.href}
                  href={link.href}
                  className="whitespace-nowrap text-sm font-medium text-[#666660] hover:text-[#171717] transition-colors"
                >
                  {link.label}
                </a>
              ))}
            </nav>

            <div className="hidden lg:flex shrink-0 items-center gap-4">
              <a
                href={LINKS.github}
                target="_blank"
                rel="noreferrer"
                className="whitespace-nowrap text-sm font-medium text-[#666660] hover:text-[#171717] transition-colors"
              >
                GitHub
              </a>
              <a
                href={LINKS.downloadWindowsExe}
                className="inline-flex shrink-0 whitespace-nowrap items-center gap-1.5 rounded-full bg-[#171717] px-5 py-2.5 text-sm font-semibold text-[#F8F7F2] hover:bg-[#7C5CE6] transition-colors"
              >
                <Download className="h-3.5 w-3.5 shrink-0" />
                Download free
              </a>
            </div>

            <button
              type="button"
              aria-label={menuOpen ? "Close menu" : "Open menu"}
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen((o) => !o)}
              className="lg:hidden inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-[#E4E1D7] bg-[#FFFFFF] text-[#171717] cursor-pointer"
            >
              {menuOpen ? <X className="h-5 w-5" /> : <Menu className="h-5 w-5" />}
            </button>
          </div>

          <AnimatePresence>
            {menuOpen ? (
              <motion.div
                initial={{ opacity: 0, height: 0 }}
                animate={{ opacity: 1, height: "auto" }}
                exit={{ opacity: 0, height: 0 }}
                transition={{ duration: 0.2 }}
                className="lg:hidden overflow-hidden border-t border-[#E4E1D7] bg-[#F8F7F2]"
              >
                <div className="flex flex-col gap-1 px-5 sm:px-6 py-5">
                  {NAV_LINKS.map((link) => (
                    <a
                      key={link.href}
                      href={link.href}
                      onClick={() => setMenuOpen(false)}
                      className="rounded-xl px-3 py-2.5 text-base font-medium text-[#171717] hover:bg-[#EFECE4]"
                    >
                      {link.label}
                    </a>
                  ))}
                  <a
                    href={LINKS.github}
                    target="_blank"
                    rel="noreferrer"
                    className="rounded-xl px-3 py-2.5 text-base font-medium text-[#666660] hover:bg-[#EFECE4]"
                  >
                    GitHub
                  </a>
                  <a
                    href={LINKS.downloadWindowsExe}
                    onClick={() => setMenuOpen(false)}
                    className="mt-3 inline-flex items-center justify-center gap-2 rounded-full bg-[#171717] px-5 py-3 text-sm font-semibold text-[#F8F7F2]"
                  >
                    <Download className="h-4 w-4" />
                    Download for Windows
                  </a>
                </div>
              </motion.div>
            ) : null}
          </AnimatePresence>
        </header>

        <main id="top">
          {/* SECTION 2: Hero */}
          <section className="relative bg-grid-subtle border-b border-[#E4E1D7]/70">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 pt-14 pb-18 md:pt-24 md:pb-28">
              <div className="grid gap-12 lg:gap-14 lg:grid-cols-12 lg:items-end">
                <motion.div
                  initial={{ opacity: 0, y: 18 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ duration: 0.6, ease: [0.22, 1, 0.36, 1] }}
                  className="min-w-0 lg:col-span-7 space-y-6 sm:space-y-7"
                >
                  <div className="flex flex-wrap items-center gap-2.5">
                    <p className="inline-flex items-center gap-2 rounded-full border border-[#D9CCFF] bg-[#FFFFFF] px-3.5 py-1 text-[11px] font-semibold uppercase tracking-[0.14em] text-[#171717]">
                      <span className="h-2 w-2 rounded-full bg-[#A78BFA]" />
                      Free for Windows
                    </p>
                    <a
                      href="#transform"
                      className="inline-flex items-center gap-1.5 rounded-full bg-[#D9CCFF]/55 border border-[#A78BFA]/45 px-3.5 py-1 text-[11px] font-semibold text-[#171717] hover:bg-[#D9CCFF] transition-colors"
                    >
                      <Sparkles className="h-3 w-3 shrink-0 text-[#7C5CE6]" />
                      Select &amp; transform with voice
                      <span aria-hidden="true">→</span>
                    </a>
                  </div>

                  <h1 className="font-display text-[42px] sm:text-[68px] lg:text-[86px] font-bold leading-[0.94] tracking-[-0.05em] text-[#171717]">
                    Your thoughts.
                    <br />
                    <span className="text-[#7C5CE6]">Our typing.</span>
                  </h1>

                  <p className="text-base sm:text-xl leading-relaxed text-[#52524D] max-w-xl">
                    Just yap. We&apos;ll handle the typing. Speak naturally and watch
                    your words turn into clean, ready-to-send text right inside
                    every app you use.
                  </p>

                  <div className="flex flex-wrap items-center gap-3.5 pt-2">
                    <a
                      href={LINKS.downloadWindowsExe}
                      className="inline-flex items-center gap-2 rounded-full bg-[#171717] px-6 sm:px-7 py-3.5 sm:py-4 text-sm font-semibold text-[#F8F7F2] hover:bg-[#7C5CE6] transition-colors"
                    >
                      <Download className="h-4 w-4 shrink-0" />
                      Download for Windows
                    </a>
                    <a
                      href="#how-it-works"
                      className="inline-flex items-center gap-1.5 rounded-full border border-[#D4D1C7] bg-[#FFFFFF] px-5 sm:px-6 py-3.5 sm:py-4 text-sm font-semibold text-[#171717] hover:border-[#171717] transition-colors"
                    >
                      See how it works
                      <ArrowDownRight className="h-4 w-4 shrink-0" />
                    </a>
                  </div>

                  <p className="text-xs text-[#858585] flex flex-wrap items-center gap-x-4 gap-y-1">
                    <span>No account needed</span>
                    <span>·</span>
                    <span>Free to use</span>
                    <span>·</span>
                    <span>macOS &amp; Linux coming soon</span>
                  </p>
                </motion.div>

                {/* Hero visual: realistic floating JusYap composition */}
                <motion.div
                  initial={{ opacity: 0, y: 26 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ duration: 0.7, delay: 0.1, ease: [0.22, 1, 0.36, 1] }}
                  className="min-w-0 lg:col-span-5"
                >
                  <div className="rounded-[26px] border border-[#E4E1D7] bg-[#FFFFFF] p-5 sm:p-6 shadow-[0_32px_70px_-34px_rgba(23,23,23,0.22)] space-y-5">
                    {/* Floating recorder pill */}
                    <div className="flex items-center justify-between gap-2.5 sm:gap-3 rounded-full bg-[#171717] px-3.5 sm:px-5 py-3 text-[#F8F7F2]">
                      <div className="flex min-w-0 items-center gap-2.5 sm:gap-3">
                        <span className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-[#A78BFA]/20">
                          <Mic className="h-3.5 w-3.5 text-[#D9CCFF]" />
                        </span>
                        <Waveform active bars={9} tone="lavender" className="h-5 shrink-0" />
                      </div>
                      <span className="shrink-0 rounded-full bg-[#2A2A2A] px-2.5 py-0.5 text-[11px] font-medium text-[#D9CCFF]">
                        Listening
                      </span>
                    </div>

                    {/* User speaks */}
                    <div className="rounded-2xl bg-[#F8F7F2] border border-[#EFECE4] p-4 space-y-1.5">
                      <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-[#858585]">
                        You speak
                      </p>
                      <p className="text-sm leading-relaxed text-[#52524D]">
                        “Hey, can you send me the project update by tomorrow morning?”
                      </p>
                    </div>

                    {/* Arrow divider */}
                    <div className="flex items-center gap-3 text-[#7C5CE6]" aria-hidden="true">
                      <span className="h-px flex-1 bg-[#E4E1D7]" />
                      <Sparkles className="h-4 w-4" />
                      <span className="h-px flex-1 bg-[#E4E1D7]" />
                    </div>

                    {/* JusYap output */}
                    <div className="rounded-2xl bg-[#D9CCFF]/35 border border-[#A78BFA]/45 p-4 space-y-1.5">
                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="text-[11px] font-semibold uppercase tracking-[0.12em] text-[#7C5CE6]">
                          JusYap writes
                        </p>
                        <span className="text-[10px] font-semibold uppercase tracking-[0.1em] text-[#171717]/70">
                          Professional
                        </span>
                      </div>
                      <p className="font-display text-[16px] sm:text-[17px] font-semibold leading-snug tracking-[-0.015em] text-[#171717]">
                        “Hey, could you please send me the project update by tomorrow morning?”
                      </p>
                    </div>
                  </div>
                </motion.div>
              </div>
            </div>
          </section>

          {/* SECTION 3: Brand Statement */}
          <section className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-32">
            <motion.div {...reveal} className="max-w-4xl space-y-6">
              <h2 className="font-display text-[34px] sm:text-[54px] md:text-[68px] font-bold leading-[0.98] tracking-[-0.045em]">
                Your brain moves
                <br />
                faster than{" "}
                <span className="inline-block rounded-2xl bg-[#D9CCFF] px-3 pb-1 text-[#171717]">
                  your fingers.
                </span>
              </h2>
              <p className="text-base sm:text-lg md:text-xl leading-relaxed text-[#666660] max-w-2xl">
                Great ideas shouldn&apos;t get stuck behind a keyboard. Whether
                you&apos;re replying to an email, capturing a late-night thought,
                or texting a friend, just say it.
              </p>
            </motion.div>
          </section>

          {/* SECTION 4: How It Works */}
          <section id="how-it-works" className="border-y border-[#E4E1D7] bg-[#FFFFFF]">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-28 space-y-12 sm:space-y-14">
              <motion.div {...reveal} className="flex flex-col md:flex-row md:items-end justify-between gap-6">
                <div className="space-y-2">
                  <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                    How it works
                  </p>
                  <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                    Three steps. Zero typing.
                  </h2>
                </div>
                <p className="text-sm text-[#666660] max-w-sm">
                  Set it up once in two minutes. After that, it lives quietly until you need it.
                </p>
              </motion.div>

              <div className="grid gap-8 md:grid-cols-3">
                {[
                  {
                    num: "01",
                    title: "Speak",
                    desc: "Press your shortcut and say whatever is on your mind. No need to slow down.",
                    visual: (
                      <div className="flex items-center justify-center min-h-[7rem] py-4 rounded-2xl bg-[#171717] px-5 gap-3.5 sm:gap-4">
                        <span className="h-9 w-9 shrink-0 rounded-full bg-[#A78BFA]/20 inline-flex items-center justify-center">
                          <Mic className="h-4 w-4 text-[#D9CCFF]" />
                        </span>
                        <Waveform active bars={12} tone="lavender" className="h-9 shrink-0" />
                      </div>
                    ),
                  },
                  {
                    num: "02",
                    title: "JusYap listens",
                    desc: "Your speech becomes clean, natural text — filler words out, tone just right.",
                    visual: (
                      <div className="flex flex-col justify-center gap-2 min-h-[7rem] py-4 rounded-2xl bg-[#D9CCFF]/45 px-5 border border-[#A78BFA]/35">
                        <span className="h-2 w-3/4 rounded-full bg-[#171717]/15" />
                        <span className="h-2.5 w-full rounded-full bg-[#7C5CE6]/45" />
                        <span className="h-2 w-2/3 rounded-full bg-[#171717]/25" />
                      </div>
                    ),
                  },
                  {
                    num: "03",
                    title: "Get things done",
                    desc: "Your polished words drop straight into the app where your cursor already is.",
                    visual: (
                      <div className="flex flex-col justify-center gap-1.5 min-h-[7rem] py-4 rounded-2xl bg-[#F8F7F2] px-5 border border-[#E4E1D7]">
                        <span className="text-[10px] font-semibold uppercase tracking-[0.12em] text-[#858585]">
                          Gmail · Inserted
                        </span>
                        <p className="font-display text-sm font-semibold text-[#171717]">
                          “Sounds good — let&apos;s ship it tomorrow morning.”
                        </p>
                      </div>
                    ),
                  },
                ].map((step) => (
                  <motion.div key={step.num} {...reveal} className="min-w-0 space-y-5">
                    {step.visual}
                    <div className="space-y-1.5">
                      <p className="font-display text-xs font-bold tracking-[0.14em] text-[#7C5CE6]">
                        {step.num}
                      </p>
                      <h3 className="font-display text-2xl font-bold tracking-[-0.03em]">
                        {step.title}
                      </h3>
                      <p className="text-sm leading-relaxed text-[#666660]">{step.desc}</p>
                    </div>
                  </motion.div>
                ))}
              </div>
            </div>
          </section>

          {/* SECTION 5: Interactive Product Showcase */}
          <section id="product" className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-32 space-y-10">
            <motion.div {...reveal} className="space-y-3 max-w-2xl">
              <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                Try the vibe
              </p>
              <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                Less keyboard. More conversation.
              </h2>
              <p className="text-base text-[#666660]">
                Switch between tones to see how JusYap shapes the same casual speech for every app you open.
              </p>
            </motion.div>

            <motion.div {...reveal}>
              <InteractiveDemo />
            </motion.div>
          </section>

          {/* SECTION 5B: Voice-Powered Text Transformation */}
          <section id="transform" className="border-t border-[#E4E1D7] bg-[#FFFFFF]">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-32 space-y-10 sm:space-y-12">
              <motion.div
                {...reveal}
                className="flex flex-col lg:flex-row lg:items-end justify-between gap-6"
              >
                <div className="space-y-3 max-w-2xl min-w-0">
                  <p className="inline-flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                    <Sparkles className="h-3.5 w-3.5 shrink-0" />
                    Voice Transform
                  </p>
                  <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em] leading-[1.02]">
                    Already wrote it?
                    <br />
                    <span className="text-[#7C5CE6]">Say how to change it.</span>
                  </h2>
                  <p className="text-base text-[#666660] max-w-xl">
                    Select text in any app, press{" "}
                    <kbd className="whitespace-nowrap rounded-md border border-[#E4E1D7] bg-[#F8F7F2] px-1.5 py-0.5 font-mono text-xs font-semibold text-[#171717]">
                      Ctrl + Alt + T
                    </kbd>
                    , and tell JusYap what you want — shorter, friendlier, bulleted, or
                    fixed. No copying into another tab.
                  </p>
                </div>

                {/* Compact 4-step workflow pill */}
                <div className="inline-flex max-w-full flex-wrap items-center gap-2 rounded-2xl border border-[#E4E1D7] bg-[#F8F7F2] px-4 py-3 text-xs font-semibold text-[#171717] self-start lg:self-auto">
                  <span>Select</span>
                  <span className="text-[#A78BFA]" aria-hidden="true">→</span>
                  <span>Speak</span>
                  <span className="text-[#A78BFA]" aria-hidden="true">→</span>
                  <span>Review</span>
                  <span className="text-[#A78BFA]" aria-hidden="true">→</span>
                  <span className="rounded-full bg-[#D9CCFF] px-2.5 py-0.5 text-[#171717]">
                    Replace
                  </span>
                </div>
              </motion.div>

              <motion.div {...reveal}>
                <TransformShowcase />
              </motion.div>
            </div>
          </section>

          {/* SECTION 5C: Local & Cloud Models (featuring TinyASR by Telegram) */}
          <section id="models" className="border-t border-[#E4E1D7] bg-[#F8F7F2]">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-28 space-y-10 sm:space-y-12">
              <motion.div
                {...reveal}
                className="flex flex-col lg:flex-row lg:items-end justify-between gap-6"
              >
                <div className="space-y-2 max-w-2xl">
                  <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                    On-device &amp; Cloud
                  </p>
                  <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                    Your voice. Your choice of engine.
                  </h2>
                </div>
                <p className="text-sm text-[#666660] max-w-sm">
                  Go completely offline with zero API keys, or bring your own cloud key — JusYap never switches behind your back.
                </p>
              </motion.div>

              <div className="grid gap-5 md:grid-cols-3">
                {ENGINE_OPTIONS.map((engine) => (
                  <motion.article
                    key={engine.name}
                    {...reveal}
                    className={`min-w-0 rounded-[24px] border p-6 sm:p-7 flex flex-col justify-between gap-7 transition-colors ${
                      engine.highlight
                        ? "border-[#A78BFA] bg-[#171717] text-[#F8F7F2]"
                        : "border-[#E4E1D7] bg-[#FFFFFF] text-[#171717] hover:border-[#A78BFA]"
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span
                        className={`rounded-full px-3 py-1 text-[11px] font-semibold tracking-[0.06em] uppercase ${
                          engine.highlight
                            ? "bg-[#A78BFA]/20 text-[#D9CCFF]"
                            : "bg-[#D9CCFF]/55 text-[#171717]"
                        }`}
                      >
                        {engine.badge}
                      </span>
                      <span
                        className={`text-xs font-medium ${
                          engine.highlight ? "text-[#D9CCFF]/85" : "text-[#858585]"
                        }`}
                      >
                        {engine.origin}
                      </span>
                    </div>

                    <div className="space-y-3">
                      <h3 className="font-display text-2xl sm:text-[28px] font-bold tracking-[-0.03em]">
                        {engine.name}
                      </h3>
                      <p
                        className={`text-sm leading-relaxed ${
                          engine.highlight ? "text-[#D9D6CE]" : "text-[#666660]"
                        }`}
                      >
                        {engine.description}
                      </p>
                    </div>

                    <p
                      className={`pt-4 border-t text-xs leading-relaxed ${
                        engine.highlight
                          ? "border-[#2E2E2E] text-[#A8A59E]"
                          : "border-[#EFECE4] text-[#858585]"
                      }`}
                    >
                      {engine.detail}
                    </p>
                  </motion.article>
                ))}
              </div>
            </div>
          </section>

          {/* SECTION 6: Feature Highlights */}
          <section id="features" className="border-t border-[#E4E1D7] bg-[#F0EEE6]/60">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-28 space-y-12 sm:space-y-14">
              <motion.div {...reveal} className="max-w-2xl space-y-2">
                <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                  Features
                </p>
                <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                  Built for people who have things to say.
                </h2>
              </motion.div>

              <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
                {FEATURES.map((feat, i) => (
                  <motion.article
                    key={feat.title}
                    {...reveal}
                    className={`min-w-0 rounded-[22px] border border-[#E4E1D7] bg-[#FFFFFF] p-6 lg:p-8 flex flex-col justify-between gap-6 hover:border-[#A78BFA] transition-colors ${
                      feat.span ?? ""
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="font-display text-xs font-bold text-[#858585]">
                        0{i + 1}
                      </span>
                      {feat.badge ? (
                        <span className="rounded-full bg-[#D9CCFF]/60 px-2.5 py-0.5 text-[11px] font-semibold text-[#171717]">
                          {feat.badge}
                        </span>
                      ) : null}
                    </div>
                    <div className="space-y-2">
                      <h3 className="font-display text-2xl font-bold tracking-[-0.03em] text-[#171717]">
                        {feat.title}
                      </h3>
                      <p className="text-sm sm:text-base leading-relaxed text-[#666660]">
                        {feat.description}
                      </p>
                    </div>
                  </motion.article>
                ))}
              </div>
            </div>
          </section>

          {/* SECTION 7: Use Cases */}
          <section className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-32 space-y-12 sm:space-y-14">
            <motion.div {...reveal} className="max-w-2xl space-y-2">
              <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                Who it&apos;s for
              </p>
              <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                Everyone has something to yap about.
              </h2>
            </motion.div>

            <div className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
              {USE_CASES.map((item, idx) => (
                <motion.div
                  key={item.audience}
                  {...reveal}
                  className={`min-w-0 rounded-[24px] border border-[#E4E1D7]/70 p-6 sm:p-7 flex flex-col justify-between min-h-[200px] sm:min-h-[210px] ${
                    item.accentBg
                  } ${idx === 0 ? "sm:col-span-2 lg:col-span-1" : ""}`}
                >
                  <span className="text-xs font-semibold uppercase tracking-[0.12em] opacity-70">
                    {item.tag}
                  </span>
                  <div className="space-y-2 pt-8">
                    <h3 className="font-display text-2xl font-bold tracking-[-0.03em]">
                      {item.audience}
                    </h3>
                    <p className="text-sm leading-relaxed opacity-85">{item.line}</p>
                  </div>
                </motion.div>
              ))}
            </div>
          </section>

          {/* SECTION 8: Personality */}
          <section className="border-y border-[#E4E1D7] bg-[#FFFFFF]">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-20 md:py-32 text-center space-y-6">
              <motion.div {...reveal} className="space-y-5">
                <p className="text-xs font-semibold uppercase tracking-[0.16em] text-[#7C5CE6]">
                  Stop typing. Start yapping.
                </p>
                <h2 className="font-display text-[48px] sm:text-[84px] md:text-[112px] font-bold leading-[0.9] tracking-[-0.055em] text-[#171717]">
                  More yap.
                  <br />
                  <span className="text-[#A78BFA]">Less tap.</span>
                </h2>
                <p className="text-base sm:text-lg md:text-xl text-[#666660] max-w-md mx-auto pt-2">
                  Your keyboard has had a good run. Give your voice a chance.
                </p>
              </motion.div>
            </div>
          </section>

          {/* SECTION 9: FAQ */}
          <section id="faq" className="mx-auto max-w-4xl px-5 sm:px-6 py-20 md:py-32 space-y-10 sm:space-y-12">
            <motion.div {...reveal} className="space-y-2">
              <p className="text-xs font-semibold uppercase tracking-[0.14em] text-[#7C5CE6]">
                FAQ
              </p>
              <h2 className="font-display text-3xl sm:text-5xl font-bold tracking-[-0.04em]">
                Questions, answered simply.
              </h2>
            </motion.div>

            <motion.div {...reveal}>
              <FaqAccordion />
            </motion.div>
          </section>

          {/* SECTION 10: Final CTA */}
          <section className="mx-auto max-w-6xl px-5 sm:px-6 pb-20 md:pb-28">
            <motion.div
              {...reveal}
              className="rounded-[28px] sm:rounded-[32px] bg-[#171717] text-[#F8F7F2] px-6 py-12 sm:px-10 sm:py-16 lg:px-16 lg:py-24 flex flex-col lg:flex-row lg:items-end justify-between gap-8 lg:gap-10"
            >
              <div className="space-y-4 min-w-0">
                <h2 className="font-display text-[38px] sm:text-[56px] lg:text-[72px] font-bold leading-[0.95] tracking-[-0.05em]">
                  Got something
                  <br />
                  to say?
                </h2>
                <p className="text-lg sm:text-xl md:text-2xl text-[#D9CCFF] font-display font-medium tracking-[-0.02em]">
                  Then stop typing it.
                </p>
              </div>

              <div className="flex flex-col sm:flex-row sm:flex-wrap gap-3 lg:shrink-0">
                <a
                  href={LINKS.downloadWindowsExe}
                  className="inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-full bg-[#A78BFA] px-7 py-4 text-sm font-bold text-[#171717] hover:bg-[#D9CCFF] transition-colors"
                >
                  <Download className="h-4 w-4 shrink-0" />
                  Download for Windows
                </a>
                <a
                  href={LINKS.releases}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center justify-center gap-1.5 whitespace-nowrap rounded-full border border-[#3A3A3A] px-6 py-4 text-sm font-semibold text-[#F8F7F2] hover:border-[#A78BFA] transition-colors"
                >
                  All releases
                  <ArrowUpRight className="h-4 w-4 shrink-0" />
                </a>
              </div>
            </motion.div>
          </section>
        </main>

        {/* SECTION 11: Footer */}
        <footer className="border-t border-[#E4E1D7] bg-[#F8F7F2]">
          <div className="mx-auto max-w-6xl px-5 sm:px-6 py-14 flex flex-col md:flex-row justify-between gap-10">
            <div className="space-y-3 max-w-xs">
              <JusYapLogo />
              <p className="text-sm text-[#666660] leading-relaxed">
                Free voice-to-text for people with a lot to say.
              </p>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 gap-8 sm:gap-10 text-sm">
              <div className="space-y-3">
                <p className="font-display font-semibold text-[#171717]">Product</p>
                <ul className="space-y-2 text-[#666660]">
                  <li><a href="#how-it-works" className="hover:text-[#171717]">How it works</a></li>
                  <li><a href="#product" className="hover:text-[#171717]">Try preview</a></li>
                  <li><a href="#transform" className="hover:text-[#171717]">Voice Transform</a></li>
                  <li><a href="#models" className="hover:text-[#171717]">Local &amp; Cloud</a></li>
                  <li><a href="#features" className="hover:text-[#171717]">Features</a></li>
                  <li><a href="#faq" className="hover:text-[#171717]">FAQ</a></li>
                </ul>
              </div>
              <div className="space-y-3">
                <p className="font-display font-semibold text-[#171717]">Download</p>
                <ul className="space-y-2 text-[#666660]">
                  <li><a href={LINKS.downloadWindowsExe} className="hover:text-[#171717]">Windows (.exe)</a></li>
                  <li><a href={LINKS.downloadWindowsMsi} className="hover:text-[#171717]">Windows (.msi)</a></li>
                  <li className="text-[#858585]">macOS &amp; Linux (coming soon)</li>
                  <li><a href={LINKS.releases} target="_blank" rel="noreferrer" className="hover:text-[#171717]">Releases</a></li>
                </ul>
              </div>
              <div className="space-y-3">
                <p className="font-display font-semibold text-[#171717]">Contact</p>
                <ul className="space-y-2 text-[#666660]">
                  <li>
                    <a
                      href={`mailto:${LINKS.contactEmail}`}
                      className="hover:text-[#171717] transition-colors"
                    >
                      {LINKS.contactEmail}
                    </a>
                  </li>
                  <li>
                    <a
                      href={LINKS.github}
                      target="_blank"
                      rel="noreferrer"
                      className="hover:text-[#171717] transition-colors"
                    >
                      GitHub
                    </a>
                  </li>
                </ul>
              </div>
            </div>
          </div>

          <div className="border-t border-[#E4E1D7]">
            <div className="mx-auto max-w-6xl px-5 sm:px-6 py-5 flex flex-wrap items-center justify-between gap-2 text-xs text-[#858585]">
              <span>Made for people with a lot to say.</span>
              <span>© {new Date().getFullYear()} jusyap</span>
            </div>
          </div>
        </footer>
      </div>
    </MotionConfig>
  );
}
