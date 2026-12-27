interface LogoProps {
  inverted?: boolean;
  className?: string;
}

/** Minimal geometric app icon: rounded square with stylized 'J' voice-bar motif. */
export function JusYapIcon({ inverted = false, className = "h-8 w-8" }: LogoProps) {
  const bg = inverted ? "#F8F7F2" : "#171717";
  const bar1 = inverted ? "#7C5CE6" : "#D9CCFF";
  const bar2 = "#A78BFA";
  const stem = inverted ? "#171717" : "#F8F7F2";

  return (
    <svg
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      className={className}
    >
      <rect width="64" height="64" rx="18" fill={bg} />
      <rect x="19" y="18" width="6.5" height="17" rx="3.25" fill={bar1} />
      <rect x="29.5" y="14" width="6.5" height="25" rx="3.25" fill={bar2} />
      <path
        d="M36 29v10c0 6.2-4.8 11-11 11h-3"
        stroke={stem}
        strokeWidth="5.2"
        strokeLinecap="round"
      />
    </svg>
  );
}

/** Distinctive lowercase typographic wordmark with signature electric-lavender pulse dot. */
export function JusYapLogo({ inverted = false }: LogoProps) {
  return (
    <span className="inline-flex items-center gap-2.5 select-none">
      <JusYapIcon inverted={inverted} className="h-7 w-7 shrink-0" />
      <span
        className={`font-display text-[21px] font-bold tracking-[-0.045em] leading-none ${
          inverted ? "text-[#F8F7F2]" : "text-[#171717]"
        }`}
      >
        jusyap
        <span
          aria-hidden="true"
          className="inline-block h-[6px] w-[6px] rounded-full bg-[#A78BFA] ml-[2px] mb-[1px] align-baseline"
        />
      </span>
    </span>
  );
}
