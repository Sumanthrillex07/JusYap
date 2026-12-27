export const LINKS = {
  github: "https://github.com/Sumanthrillex07/JusYap",
  releases: "https://github.com/Sumanthrillex07/JusYap/releases/latest",
  downloadWindowsExe:
    "https://github.com/Sumanthrillex07/JusYap/releases/download/v0.1.9/JusYap_0.1.9_x64-setup.exe",
  downloadWindowsMsi:
    "https://github.com/Sumanthrillex07/JusYap/releases/download/v0.1.9/JusYap_0.1.9_x64_en-US.msi",
  macActionsBuild:
    "https://github.com/Sumanthrillex07/JusYap/actions/runs/52107093344",
  license: "https://github.com/Sumanthrillex07/JusYap/blob/main/LICENSE",
} as const;

export interface DemoPreset {
  id: string;
  mode: string;
  app: string;
  spoken: string;
  output: string;
  toneNote: string;
}

export const DEMO_PRESETS: readonly DemoPreset[] = [
  {
    id: "casual",
    mode: "Casual",
    app: "WhatsApp",
    spoken:
      "hey um are we still on for coffee tomorrow at like five or should we push it to friday maybe",
    output: "Hey! Are we still on for coffee tomorrow around 5, or should we push it to Friday?",
    toneNote: "Warm, relaxed, keeps your personality.",
  },
  {
    id: "professional",
    mode: "Professional",
    app: "Gmail",
    spoken:
      "hey can you send me the project update by tomorrow morning so i can review it before the client call",
    output:
      "Hi, could you please share the project update by tomorrow morning so I can review it before the client call?",
    toneNote: "Clear, polite, ready to hit send.",
  },
  {
    id: "smart",
    mode: "Smart",
    app: "Notion",
    spoken:
      "so for the launch checklist we need to double check onboarding copy then test the dark theme and update the faq page",
    output:
      "Launch checklist: double-check the onboarding copy, test dark mode, and update the FAQ page.",
    toneNote: "Cuts filler words and tightens the flow.",
  },
  {
    id: "developer",
    mode: "Developer",
    app: "VS Code",
    spoken:
      "note to self refactor useTheme hook so data dash theme updates cleanly without flashing on reload",
    output:
      "Refactor the useTheme hook so data-theme updates cleanly without flashing on reload.",
    toneNote: "Keeps names, identifiers, and intent intact.",
  },
  {
    id: "standard",
    mode: "Standard",
    app: "Notepad",
    spoken: "pick up groceries milk bread coffee beans and call mom back around seven",
    output: "Pick up groceries: milk, bread, coffee beans, and call Mom back around 7.",
    toneNote: "Light cleanup without rewriting your words.",
  },
];

export const FEATURES: ReadonlyArray<{
  title: string;
  description: string;
  span?: string;
}> = [
  {
    title: "Talk naturally",
    description:
      "No robotic dictation. Ramble, pause, switch between English, Hindi, or Telugu mid-thought — JusYap keeps up.",
    span: "md:col-span-2",
  },
  {
    title: "Clean, readable text",
    description:
      "Filler words vanish. Punctuation lands right. Your rough thought becomes a sentence you're proud to send.",
  },
  {
    title: "Adapts to every app",
    description:
      "Casual in WhatsApp. Crisp in Gmail. Sharp in VS Code. JusYap automatically switches tone based on where you're typing.",
  },
  {
    title: "Your voice stays yours",
    description:
      "Audio lives in memory only and is never saved to disk. No mandatory account, no subscription, and you control your own AI key.",
    span: "md:col-span-2",
  },
  {
    title: "Less friction, more flow",
    description:
      "Hit one shortcut from anywhere, say what you mean, and keep moving without breaking your train of thought.",
    span: "md:col-span-3",
  },
];

export const USE_CASES: ReadonlyArray<{
  audience: string;
  line: string;
  tag: string;
  accentBg: string;
}> = [
  {
    audience: "Developers",
    line: "Capture architecture thoughts, write PR notes, and leave clearer docs without breaking flow.",
    tag: "VS Code · Notes",
    accentBg: "bg-[#171717] text-[#F8F7F2]",
  },
  {
    audience: "Professionals",
    line: "Turn quick voice memos into polished emails, updates, and Slack replies in seconds.",
    tag: "Gmail · Slack",
    accentBg: "bg-[#D9CCFF] text-[#171717]",
  },
  {
    audience: "Students",
    line: "Get study notes, essay outlines, and late-night ideas down before they slip away.",
    tag: "Notion · Docs",
    accentBg: "bg-[#FFFFFF] text-[#171717]",
  },
  {
    audience: "Creators",
    line: "Ramble out scripts, hooks, captions, and drafts the way you actually speak.",
    tag: "Drafts · Social",
    accentBg: "bg-[#A78BFA] text-[#171717]",
  },
  {
    audience: "Everyday users",
    line: "Stop thumb-typing every single message, reminder, and reply on your computer.",
    tag: "WhatsApp · Anywhere",
    accentBg: "bg-[#F0EEE6] text-[#171717]",
  },
];

export const FAQS: ReadonlyArray<{ q: string; a: string }> = [
  {
    q: "What exactly is JusYap?",
    a: "JusYap is a free, lightweight desktop app that turns your natural speech into clean, ready-to-use text directly inside whichever app you're using.",
  },
  {
    q: "How does voice-to-text work?",
    a: "Press your global shortcut, speak normally, and stop recording. JusYap listens to your voice, cleans up the wording in the tone you want, and drops the final text right where your cursor is.",
  },
  {
    q: "Can I use JusYap for professional writing?",
    a: "Yes. Built-in modes like Professional, Smart, Casual, Developer, and Standard let you match your tone — from polished client emails to relaxed team chats — without inventing facts or changing your meaning.",
  },
  {
    q: "Does JusYap work across applications?",
    a: "Yes. It works wherever you can paste or type — including Gmail, WhatsApp, Slack, Notion, VS Code, Notepad, and browsers — and automatically remembers which tone fits each app.",
  },
  {
    q: "Is my voice data stored?",
    a: "No. Your microphone audio is processed strictly in memory and is never permanently saved to disk. Optional typing history is turned off by default, and no account is required.",
  },
  {
    q: "Which platforms are supported?",
    a: "Windows x64 installers (.exe and .msi) are available right now on GitHub Releases. macOS Apple Silicon (ARM64) builds are also built via GitHub Actions — see the Releases page for the latest download link. Linux support is planned later.",
  },
  {
    q: "Is it really free? How do I get started?",
    a: "Yes — JusYap is free and open source with no subscription. Download the installer, add your own Groq or OpenAI key right inside the app (stored safely on your device), press your shortcut, and start yapping.",
  },
];
