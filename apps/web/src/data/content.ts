export const LINKS = {
  github: "https://github.com/Sumanthrillex07/JusYap",
  releases: "https://github.com/Sumanthrillex07/JusYap/releases/latest",
  downloadWindowsExe:
    "https://github.com/Sumanthrillex07/JusYap/releases/download/v1.0.0/JusYap_1.0.0_x64-setup.exe",
  downloadWindowsMsi:
    "https://github.com/Sumanthrillex07/JusYap/releases/download/v1.0.0/JusYap_1.0.0_x64_en-US.msi",
  license: "https://github.com/Sumanthrillex07/JusYap/blob/main/LICENSE",
  contactEmail: "sumanthrillex07@gmail.com",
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

export interface TransformPreset {
  id: string;
  label: string;
  app: string;
  context: string;
  beforeText?: string;
  original: string;
  afterText?: string;
  instruction: string;
  transformed: string;
  note: string;
}

export const TRANSFORM_PRESETS: readonly TransformPreset[] = [
  {
    id: "polite",
    label: "More polite",
    app: "Gmail",
    context: "Draft reply",
    beforeText: "Hi Alex —",
    original: "I checked the issue. It is not fixed yet. Can you look into it?",
    afterText: "Thanks!",
    instruction: "Make this more professional and polite.",
    transformed:
      "I’ve reviewed the issue, but it appears to remain unresolved. Could you please take another look when you have a chance?",
    note: "Softens tone without losing urgency.",
  },
  {
    id: "shorter",
    label: "Shorter",
    app: "Slack",
    context: "#product",
    original:
      "I wanted to reach out to you because I was thinking that perhaps we could schedule a meeting sometime next week to discuss the implementation.",
    instruction: "Make this shorter.",
    transformed:
      "Could we schedule a meeting next week to discuss the implementation?",
    note: "Cuts fluff, keeps the exact ask.",
  },
  {
    id: "bullets",
    label: "Bullet points",
    app: "Notion",
    context: "Sprint notes",
    beforeText: "This week:",
    original:
      "We completed API integration, fixed authentication issues, and deployed the service to staging.",
    instruction: "Convert this into bullet points.",
    transformed:
      "• Completed API integration.\n• Fixed authentication issues.\n• Deployed the service to staging.",
    note: "Turns dense lines into clean lists.",
  },
  {
    id: "grammar",
    label: "Fix grammar",
    app: "Docs",
    context: "Status note",
    original: "I has completed the task but there is some issue in testing.",
    instruction: "Fix grammar without changing the meaning.",
    transformed:
      "I have completed the task, but there is an issue with testing.",
    note: "Fixes mistakes, leaves your voice intact.",
  },
  {
    id: "commit",
    label: "Git commit",
    app: "VS Code",
    context: "Commit message",
    original: "Added retry logic and fixed api timeout issue.",
    instruction: "Rewrite this as a clean Git commit message.",
    transformed: "fix: add retry logic and resolve API timeout issue",
    note: "Great for quick dev notes & PRs.",
  },
];

export const FEATURES: ReadonlyArray<{
  title: string;
  description: string;
  badge?: string;
  span?: string;
}> = [
  {
    title: "Talk naturally",
    description:
      "No robotic dictation. Ramble, pause, switch between English, Hindi, or Telugu mid-thought — JusYap keeps up.",
    span: "sm:col-span-2 lg:col-span-2",
  },
  {
    title: "Select & transform",
    badge: "Ctrl+Alt+T",
    description:
      "Highlight text you’ve already written, speak how you want it changed, review the rewrite, and swap it in one click.",
  },
  {
    title: "Personal dictionary",
    description:
      "Teach JusYap your names, brands, and technical terms once so they always come out spelled your way.",
  },
  {
    title: "Adapts to every app",
    description:
      "Casual in WhatsApp. Crisp in Gmail. Sharp in VS Code. JusYap automatically switches tone based on where you're typing.",
  },
  {
    title: "Quick re-paste",
    badge: "Ctrl+Alt+V",
    description:
      "Forgot to click a text box? Your last 10 transcripts stay right on your device, ready to paste with one shortcut.",
  },
  {
    title: "Local or cloud, your call",
    badge: "TinyASR · Cloud BYOK",
    description:
      "Run offline with TinyASR (by Telegram) or whisper.cpp, or use your own Groq or OpenAI key. Never switches behind your back.",
    span: "sm:col-span-2 lg:col-span-1",
  },
  {
    title: "Your voice stays yours",
    description:
      "Audio lives in memory only and is never saved to disk. Transformed text is never logged to history. No mandatory account, no subscription, and you control your own AI key.",
    span: "sm:col-span-2 lg:col-span-2",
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

export const ENGINE_OPTIONS: ReadonlyArray<{
  badge: string;
  name: string;
  origin: string;
  description: string;
  detail: string;
  highlight?: boolean;
}> = [
  {
    badge: "Local · Live",
    name: "TinyASR",
    origin: "Released by Telegram",
    description:
      "Fast, lightweight speech-to-text that runs directly on your computer — with live words appearing as you speak and zero API key required.",
    detail: "On-demand ~30–37 MB packs (English, Hindi, Telugu & more) · single language per recording",
    highlight: true,
  },
  {
    badge: "Local · Offline",
    name: "whisper.cpp",
    origin: "Offline Whisper models",
    description:
      "Download optional Whisper models inside JusYap when you want fully offline transcription with strong multilingual and mixed-language support.",
    detail: "Tiny to Large v3 Turbo · downloaded only when you choose",
  },
  {
    badge: "Cloud · BYOK",
    name: "Groq & OpenAI",
    origin: "Bring your own key",
    description:
      "Prefer ultra-fast cloud accuracy? Plug in your own key anytime. Keys stay locked safely in Windows Credential Manager.",
    detail: "No silent fallback · internet required only when you pick cloud",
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
    q: "Can JusYap rewrite text I've already written?",
    a: "Yes. Select any text in your app, press Ctrl + Alt + T, and speak an instruction — like making it shorter, friendlier, or turning it into bullet points. You always review the result before clicking Replace, and transformed text is never saved to history.",
  },
  {
    q: "Can I use JusYap offline without an API key?",
    a: "Yes. Choose TinyASR — the lightweight, live-streaming speech model released by Telegram — and download only the language pack you need (~30–37 MB for English, Hindi, Telugu, and more). You can also download optional whisper.cpp offline models inside the app. Local transcription needs no API key and never leaves your device; cloud options like Groq and OpenAI still require internet.",
  },
  {
    q: "Is my voice data stored?",
    a: "No. Your microphone audio is processed strictly in memory and is never permanently saved to disk. Optional typing history is turned off by default, and no account is required.",
  },
  {
    q: "Which platforms are supported?",
    a: "Windows x64 installers (.exe and .msi) are available right now on GitHub Releases. macOS and Linux support are planned for a future release.",
  },
  {
    q: "Is it really free? How do I get started?",
    a: "Yes — JusYap is free with no subscription. Download the installer, pick offline transcription (TinyASR by Telegram or whisper.cpp) or add your own Groq or OpenAI key inside the app (stored safely on your device), press your shortcut, and start yapping.",
  },
];
