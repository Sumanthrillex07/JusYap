import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  DEFAULT_APP_WRITING_MODES,
  IPC_PROTOCOL_VERSION,
  type AnimationLevel,
  type RecordingMode,
  type ThemePreference,
  type WritingMode,
} from "@shared/contracts/ipc";
import { useTheme } from "./hooks/useTheme";
import { Onboarding } from "./components/Onboarding";
import { PersonalDictionary } from "./components/PersonalDictionary";
import { JusYapLogo } from "./components/BrandMark";
import {
  desktopApi,
  isTauriRuntime,
  type AppInfo,
  type AppModeMapping,
  type AudioDeviceInfo,
  type DetectedAppContext,
  type EngineHealth,
  type HistoryEntry,
  type HistoryMode,
  type InsertionBehavior,
  type ModelListResult,
  type RecentTranscript,
  type SupervisorStatus,
  type TinyAsrDownloadProgress,
  type TinyAsrStatus,
  type UpdateInfo,
  type UpdateProgress,
  type WidgetPreferences,
} from "./lib/tauriBridge";

type SectionId =
  | "general"
  | "voice"
  | "recent"
  | "shortcuts"
  | "transcription"
  | "ai-models"
  | "writing"
  | "dictionary"
  | "applications"
  | "appearance"
  | "privacy"
  | "about";

const NAV_ITEMS: ReadonlyArray<{
  id: SectionId;
  label: string;
  phase?: string;
}> = [
  { id: "general", label: "General" },
  { id: "voice", label: "Voice" },
  { id: "recent", label: "Recent" },
  { id: "shortcuts", label: "Shortcuts" },
  { id: "transcription", label: "Transcription" },
  { id: "ai-models", label: "AI Models" },
  { id: "writing", label: "Writing" },
  { id: "dictionary", label: "Dictionary" },
  { id: "applications", label: "Applications" },
  { id: "appearance", label: "Appearance" },
  { id: "privacy", label: "Privacy" },
  { id: "about", label: "About" },
];

const WRITING_MODE_OPTIONS: ReadonlyArray<{
  value: WritingMode;
  label: string;
  summary: string;
}> = [
  { value: "standard", label: "Standard", summary: "Spelling & basic grammar, minimal edits." },
  { value: "smart", label: "Smart", summary: "Clearer structure and fewer repetitions." },
  { value: "professional", label: "Professional", summary: "Polished workplace and email tone." },
  { value: "developer", label: "Developer", summary: "Preserves code, commands, paths, and APIs." },
  { value: "casual", label: "Casual", summary: "Warm, natural, conversational phrasing." },
];

const LANGUAGE_OPTIONS: ReadonlyArray<{ value: string; label: string }> = [
  { value: "auto", label: "Auto-detect" },
  { value: "en", label: "English" },
  { value: "hi", label: "Hindi" },
  { value: "te", label: "Telugu" },
  { value: "es", label: "Spanish" },
  { value: "fr", label: "French" },
  { value: "de", label: "German" },
  { value: "ja", label: "Japanese" },
];

const PROVIDER_FALLBACK_OPTIONS: ReadonlyArray<{
  id: string;
  label: string;
  kind: "local" | "cloud";
  privacy: string;
}> = [
  {
    id: "tinyasr",
    label: "TinyASR (Local)",
    kind: "local",
    privacy: "Live streaming on device. No API key required.",
  },
  {
    id: "faster_whisper",
    label: "Faster-Whisper (Local)",
    kind: "local",
    privacy: "Runs on device. Audio never leaves your computer.",
  },
  {
    id: "whisper_cpp",
    label: "whisper.cpp (Local)",
    kind: "local",
    privacy: "Runs on device via local whisper-cli binary.",
  },
  {
    id: "openai_whisper",
    label: "OpenAI Transcription (Cloud)",
    kind: "cloud",
    privacy: "Audio is sent to OpenAI only when explicitly selected (BYOK).",
  },
  {
    id: "groq_whisper",
    label: "Groq Whisper (Cloud)",
    kind: "cloud",
    privacy: "Audio is sent to Groq only when explicitly selected (BYOK).",
  },
];

const AI_PROVIDERS_UI: ReadonlyArray<{
  id: string;
  label: string;
  recommendedModel: string;
  requiresKey: boolean;
  privacy: string;
}> = [
  { id: "groq", label: "Groq", recommendedModel: "openai/gpt-oss-20b", requiresKey: true, privacy: "Transcript sent to Groq (BYOK)." },
  { id: "openai", label: "OpenAI", recommendedModel: "gpt-4o-mini", requiresKey: true, privacy: "Transcript sent to OpenAI (BYOK)." },
  { id: "gemini", label: "Google Gemini", recommendedModel: "gemini-2.5-flash", requiresKey: true, privacy: "Transcript sent to Google Gemini (BYOK)." },
  { id: "anthropic", label: "Anthropic Claude", recommendedModel: "claude-3-5-haiku-latest", requiresKey: true, privacy: "Transcript sent to Anthropic (BYOK)." },
  { id: "ollama", label: "Ollama (Local)", recommendedModel: "llama3.2", requiresKey: false, privacy: "Runs locally at 127.0.0.1:11434." },
  { id: "openai_compatible", label: "OpenAI-Compatible", recommendedModel: "default", requiresKey: true, privacy: "Sent to your custom endpoint." },
];

const THEME_OPTIONS: ReadonlyArray<{ value: ThemePreference; label: string }> = [
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
  { value: "system", label: "System" },
];

export function App() {
  const { preference, resolvedTheme, setPreference } = useTheme();
  const [section, setSection] = useState<SectionId>("general");
  const inTauri = isTauriRuntime();

  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [writingMode, setWritingMode] = useState<WritingMode>("smart");
  const [minimizeToTray, setMinimizeToTray] = useState(true);
  const [insertionBehavior, setInsertionBehavior] = useState<InsertionBehavior>("auto_insert");
  const [shortcutAccel, setShortcutAccel] = useState("Control+Shift+Space");
  const [pasteLastAccel, setPasteLastAccel] = useState("Control+Alt+V");
  const [pasteLastMessage, setPasteLastMessage] = useState<string | null>(null);
  const [transformAccel, setTransformAccel] = useState("Control+Alt+T");
  const [transformShortcutMessage, setTransformShortcutMessage] = useState<string | null>(null);
  const [recordingMode, setRecordingMode] = useState<RecordingMode>("toggle");
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState<string>("");
  const [transcriptionProvider, setTranscriptionProvider] = useState("groq_whisper");
  const [spokenLanguage, setSpokenLanguage] = useState("auto");
  const [outputLanguage, setOutputLanguage] = useState("auto");
  const [modelCatalog, setModelCatalog] = useState<ModelListResult | null>(null);
  const [tinyasrStatus, setTinyasrStatus] = useState<TinyAsrStatus | null>(null);
  const [tinyasrDownload, setTinyasrDownload] = useState<{
    id: string;
    percent: number;
    status: string;
  } | null>(null);
  const [tinyasrError, setTinyasrError] = useState<string | null>(null);
  const [tinyasrMessage, setTinyasrMessage] = useState<string | null>(null);
  const [sttMessage, setSttMessage] = useState<string | null>(null);
  const [downloadingModel, setDownloadingModel] = useState<{
    id: string;
    percent: number;
    status: string;
  } | null>(null);
  const [downloadError, setDownloadError] = useState<string | null>(null);
  const [enhancementEnabled, setEnhancementEnabled] = useState(true);
  const [primaryEnhProvider, setPrimaryEnhProvider] = useState("groq");
  const [fallbackEnhProvider, setFallbackEnhProvider] = useState<string>("");
  const [apiKeyDraft, setApiKeyDraft] = useState<Record<string, string>>({});
  const [savedKeyFlags, setSavedKeyFlags] = useState<Record<string, boolean>>({});
  const [aiMessage, setAiMessage] = useState<string | null>(null);
  const [widgetPrefs, setWidgetPrefs] = useState<WidgetPreferences>({
    position: "bottom_center",
    size: "normal",
    transparency: 0.96,
    animation_level: "normal",
    reduced_motion: false,
    waveform_style: "bars",
  });
  const [appMappings, setAppMappings] = useState<AppModeMapping[]>(
    DEFAULT_APP_WRITING_MODES.map(({ appName, mode }) => ({ pattern: appName, mode })),
  );
  const [newAppPattern, setNewAppPattern] = useState("");
  const [newAppMode, setNewAppMode] = useState<WritingMode>("smart");
  const [detectedApp, setDetectedApp] = useState<DetectedAppContext | null>(null);
  const [showOnboarding, setShowOnboarding] = useState(false);
  const [historyMode, setHistoryMode] = useState<HistoryMode>("off");
  const [retentionDays, setRetentionDays] = useState(30);
  const [analyticsOptIn, setAnalyticsOptIn] = useState(false);
  const [diagnosticLogging, setDiagnosticLogging] = useState(true);
  const [historyEntries, setHistoryEntries] = useState<HistoryEntry[]>([]);
  const [historySearch, setHistorySearch] = useState("");
  const [recentTranscripts, setRecentTranscripts] = useState<RecentTranscript[]>([]);
  const [recentMessage, setRecentMessage] = useState<string | null>(null);
  const [releaseChannel, setReleaseChannel] = useState<"stable" | "beta">("stable");
  const [availableUpdate, setAvailableUpdate] = useState<UpdateInfo | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [updateChecking, setUpdateChecking] = useState(false);
  const [updateInstalling, setUpdateInstalling] = useState(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [updateMessage, setUpdateMessage] = useState<string | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [lastTranscript, setLastTranscript] = useState<string | null>(null);
  const [activeOpId, setActiveOpId] = useState<string | null>(null);
  const [shortcutMessage, setShortcutMessage] = useState<string | null>(null);
  const [engineStatus, setEngineStatus] = useState<SupervisorStatus | null>(null);
  const [health, setHealth] = useState<EngineHealth | null>(null);
  const [engineError, setEngineError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const loadDesktopState = useCallback(async () => {
    if (!inTauri) return;
    try {
      const [info, snapshot] = await Promise.all([
        desktopApi.getAppInfo(),
        desktopApi.getSettingsSnapshot(),
      ]);
      setAppInfo(info);
      setWritingMode(snapshot.default_writing_mode);
      setMinimizeToTray(snapshot.minimize_to_tray);
      setInsertionBehavior(snapshot.insertion_behavior);
      setShortcutAccel(snapshot.shortcut.accelerator);
      setPasteLastAccel(snapshot.paste_last_shortcut);
      setTransformAccel(snapshot.transform_shortcut);
      setRecordingMode(snapshot.shortcut.recording_mode);
      setSelectedDeviceId(snapshot.selected_device_id ?? "");
      setTranscriptionProvider(snapshot.transcription_provider);
      setSpokenLanguage(snapshot.spoken_language);
      setOutputLanguage(snapshot.output_language);
      setEnhancementEnabled(snapshot.enhancement_enabled);
      setPrimaryEnhProvider(snapshot.primary_enhancement_provider);
      setFallbackEnhProvider(snapshot.fallback_enhancement_provider ?? "");
      setActiveOpId(snapshot.active_operation_id);
      setEngineStatus(snapshot.engine);
      setEngineError(snapshot.engine.last_error);
      try {
        const recentList = await desktopApi.listRecentTranscripts();
        setRecentTranscripts(recentList);
        if (recentList.length > 0) {
          setLastTranscript(recentList[0].final_text);
        }
      } catch (err) {
        setRecentMessage(
          `Could not load recent transcripts: ${err instanceof Error ? err.message : String(err)}`,
        );
      }
      const keyPairs = await Promise.all(
        AI_PROVIDERS_UI.filter((p) => p.requiresKey).map(async (p) => [
          p.id,
          await desktopApi.hasProviderApiKey(p.id).catch(() => false),
        ] as const),
      );
      setSavedKeyFlags(Object.fromEntries(keyPairs));
      void desktopApi
        .tinyasrStatus()
        .then(setTinyasrStatus)
        .catch(() => {});
      if (snapshot.engine.state === "ready") {
        const [h, devRes, catalog] = await Promise.all([
          desktopApi.getEngineHealth(),
          desktopApi.listAudioDevices().catch(() => ({ devices: [] })),
          desktopApi.listModels().catch(() => null),
        ]);
        setHealth(h);
        setDevices(devRes.devices ?? []);
        setModelCatalog(catalog);
      }
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  }, [inTauri]);

  useEffect(() => {
    void loadDesktopState();
  }, [loadDesktopState]);

  useEffect(() => {
    if (!inTauri) return;
    const unlisteners: Array<() => void> = [];
    void listen<{ event: string; payload: Record<string, unknown> }>(
      "ipc://event",
      ({ payload: ev }) => {
        if (ev.event === "engine.error") {
          setEngineError(String(ev.payload.message ?? "Engine error"));
          setActiveOpId(null);
        } else if (ev.event === "model.download.progress") {
          const status = String(ev.payload.status ?? "");
          const modelId = String(ev.payload.model_id ?? "");
          const pct = Number(ev.payload.percent ?? 0);
          const errDetail = ev.payload.error ? String(ev.payload.error) : "";
          if (status === "completed") {
            setDownloadingModel(null);
            setDownloadError(null);
            setSttMessage(`Downloaded '${modelId}'. Click "Use Model" to activate it.`);
            void handleRefreshModels();
          } else if (status === "failed") {
            setDownloadingModel(null);
            setDownloadError(
              errDetail
                ? `Download failed for '${modelId}': ${errDetail}`
                : `Download failed for '${modelId}'.`,
            );
            setSttMessage(null);
          } else if (status === "cancelled") {
            setDownloadingModel(null);
            setDownloadError(null);
            setSttMessage(`Download cancelled for '${modelId}'.`);
          } else {
            setDownloadError(null);
            setDownloadingModel({ id: modelId, percent: Math.round(pct), status });
            setSttMessage(
              status === "installing_runtime"
                ? "Installing lightweight whisper.cpp runtime (~4 MB)…"
                : `Downloading '${modelId}' (${Math.round(pct)}%)…`,
            );
          }
        } else if (ev.event === "recording.stopped") {
          setActiveOpId(null);
        } else if (ev.event === "transcription.completed") {
          const text = String(ev.payload.transcript ?? "").trim();
          if (text) {
            setEngineError(null);
            setLastTranscript(text);
          } else {
            setEngineError("No speech detected in that recording. Check your microphone input level.");
          }
        }
      },
    ).then((fn) => unlisteners.push(fn));

    void listen<string>("recording://error", ({ payload }) => {
      setEngineError(payload);
    }).then((fn) => unlisteners.push(fn));

    void listen<RecentTranscript[]>("recent://updated", ({ payload }) => {
      setRecentTranscripts(payload);
      if (payload.length > 0) {
        setLastTranscript(payload[0].final_text);
      }
    }).then((fn) => unlisteners.push(fn));

    void listen<string>("recent://notice", ({ payload }) => {
      setRecentMessage(payload);
    }).then((fn) => unlisteners.push(fn));

    // Stay live-synced with engine boot/restart/crash transitions emitted off the UI thread
    // so reopening Settings never gets stuck showing "Engine stopped" while hotkeys work.
    void listen<SupervisorStatus>("engine://state", ({ payload }) => {
      setEngineStatus(payload);
      setEngineError(payload.last_error);
      if (payload.state === "ready") {
        void Promise.all([
          desktopApi.getEngineHealth().catch(() => null),
          desktopApi.listAudioDevices().catch(() => null),
          desktopApi.listModels().catch(() => null),
        ]).then(([h, devRes, catalog]) => {
          if (h) setHealth(h);
          if (devRes?.devices) setDevices(devRes.devices);
          if (catalog) setModelCatalog(catalog);
        });
      }
    }).then((fn) => unlisteners.push(fn));

    void listen<UpdateInfo>("updater://available", ({ payload }) => {
      if (payload.available) {
        setAvailableUpdate(payload);
        setUpdateDismissed(false);
        setUpdateError(null);
      }
    }).then((fn) => unlisteners.push(fn));

    void listen<UpdateProgress>("updater://progress", ({ payload }) => {
      setUpdateProgress(payload);
    }).then((fn) => unlisteners.push(fn));

    void listen<TinyAsrDownloadProgress>("tinyasr://download-progress", ({ payload }) => {
      if (payload.status === "completed") {
        setTinyasrDownload(null);
        setTinyasrError(null);
        setTinyasrMessage(`Downloaded TinyASR pack '${payload.pack_id}'. Ready for offline live dictation.`);
        void desktopApi.tinyasrStatus().then(setTinyasrStatus).catch(() => {});
      } else if (payload.status === "failed") {
        setTinyasrDownload(null);
        setTinyasrError(payload.error || `Download failed for '${payload.pack_id}'.`);
        setTinyasrMessage(null);
      } else if (payload.status === "cancelled") {
        setTinyasrDownload(null);
        setTinyasrError(null);
        setTinyasrMessage(`Download cancelled for '${payload.pack_id}'.`);
      } else {
        setTinyasrError(null);
        setTinyasrDownload({
          id: payload.pack_id,
          percent: Math.round(payload.percent),
          status: payload.status,
        });
        setTinyasrMessage(
          payload.status === "installing_runtime"
            ? "Downloading shared Silero VAD & language ID (~6 MB)…"
            : payload.status === "verifying"
              ? `Validating '${payload.pack_id}'…`
              : `Downloading '${payload.pack_id}' (${Math.round(payload.percent)}%)…`,
        );
      }
    }).then((fn) => unlisteners.push(fn));

    return () => {
      unlisteners.forEach((fn) => fn());
    };
  }, [inTauri]);

  // Always refresh Recent Transcripts when opening the tab so missed startup events
  // or transient locks never leave the list stale or blank.
  useEffect(() => {
    if (!inTauri || section !== "recent") return;
    void desktopApi
      .listRecentTranscripts()
      .then((list) => {
        setRecentTranscripts(list);
        if (list.length > 0) {
          setLastTranscript(list[0].final_text);
        }
      })
      .catch((err) => {
        setRecentMessage(
          `Could not load recent transcripts: ${err instanceof Error ? err.message : String(err)}`,
        );
      });
  }, [inTauri, section]);

  const handleCheckUpdates = async () => {
    setUpdateError(null);
    setUpdateMessage(null);
    if (!inTauri) {
      setUpdateMessage("Update checks run inside the JusYap desktop app.");
      return;
    }
    setUpdateChecking(true);
    try {
      const info = await desktopApi.checkForUpdates(releaseChannel);
      if (info.available && info.version) {
        setAvailableUpdate(info);
        setUpdateDismissed(false);
        setUpdateMessage(`JusYap v${info.version} is available.`);
      } else {
        setAvailableUpdate(null);
        setUpdateMessage(`You're up to date (v${info.current_version}).`);
      }
    } catch (err) {
      setUpdateError(err instanceof Error ? err.message : String(err));
    } finally {
      setUpdateChecking(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (!inTauri) return;
    setUpdateError(null);
    setUpdateMessage(null);
    setUpdateInstalling(true);
    setUpdateProgress({ downloaded: 0, total: null, percent: 0 });
    try {
      await desktopApi.installUpdate(releaseChannel);
      setUpdateMessage("Installing verified update and restarting JusYap…");
    } catch (err) {
      setUpdateError(err instanceof Error ? err.message : String(err));
      setUpdateInstalling(false);
      setUpdateProgress(null);
    }
  };

  const handleRefreshHealth = async () => {
    if (!inTauri) return;
    setBusy(true);
    setEngineError(null);
    try {
      const [snapshot, h] = await Promise.all([
        desktopApi.getSettingsSnapshot(),
        desktopApi.getEngineHealth(),
      ]);
      setEngineStatus(snapshot.engine);
      setHealth(h);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRestartEngine = async () => {
    if (!inTauri) return;
    setBusy(true);
    setEngineError(null);
    try {
      const snapshot = await desktopApi.restartEngine();
      setEngineStatus(snapshot.engine);
      if (snapshot.engine.state === "ready") {
        setHealth(await desktopApi.getEngineHealth());
      }
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleWritingModeChange = async (mode: WritingMode) => {
    setWritingMode(mode);
    if (!inTauri) return;
    try {
      await desktopApi.setDefaultWritingMode(mode);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleMinimizeToTrayToggle = async (checked: boolean) => {
    setMinimizeToTray(checked);
    if (!inTauri) return;
    try {
      await desktopApi.setMinimizeToTray(checked);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleRefreshDevices = async () => {
    if (!inTauri) return;
    setEngineError(null);
    try {
      const res = await desktopApi.listAudioDevices();
      setDevices(res.devices ?? []);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDeviceSelect = async (deviceId: string) => {
    setSelectedDeviceId(deviceId);
    if (!inTauri) return;
    try {
      const matched = devices.find((d) => d.device_id === deviceId)?.name ?? null;
      await desktopApi.setSelectedDevice(deviceId || null, matched);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleInsertionBehavior = async (behavior: InsertionBehavior) => {
    setInsertionBehavior(behavior);
    if (!inTauri) return;
    try {
      await desktopApi.setInsertionBehavior(behavior);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveShortcut = async () => {
    setShortcutMessage(null);
    if (!inTauri) {
      setShortcutMessage("Shortcut changes apply inside the Tauri desktop app.");
      return;
    }
    try {
      await desktopApi.setShortcutConfig({
        accelerator: shortcutAccel.trim(),
        recording_mode: recordingMode,
      });
      setShortcutMessage("Global shortcut saved.");
    } catch (err) {
      setShortcutMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSavePasteLastShortcut = async () => {
    setPasteLastMessage(null);
    if (!inTauri) {
      setPasteLastMessage("Shortcut changes apply inside the Tauri desktop app.");
      return;
    }
    try {
      const saved = await desktopApi.setPasteLastShortcut(pasteLastAccel.trim());
      setPasteLastAccel(saved);
      setPasteLastMessage("Paste-last shortcut saved.");
    } catch (err) {
      setPasteLastMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveTransformShortcut = async () => {
    setTransformShortcutMessage(null);
    if (!inTauri) {
      setTransformShortcutMessage("Shortcut changes apply inside the Tauri desktop app.");
      return;
    }
    try {
      const saved = await desktopApi.setTransformShortcut(transformAccel.trim());
      setTransformAccel(saved);
      setTransformShortcutMessage("Transform shortcut saved.");
    } catch (err) {
      setTransformShortcutMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopyRecent = async (text: string) => {
    setRecentMessage(null);
    try {
      if (inTauri) {
        await desktopApi.copyRecentTranscript(text);
      } else {
        await navigator.clipboard?.writeText(text);
      }
      setRecentMessage("Copied to clipboard.");
    } catch (err) {
      setRecentMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handlePasteRecent = async (text: string) => {
    setRecentMessage(null);
    if (!inTauri) {
      setRecentMessage("Paste applies inside the Tauri desktop app.");
      return;
    }
    try {
      setRecentMessage(await desktopApi.pasteRecentTranscript(text));
    } catch (err) {
      setRecentMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDeleteRecent = async (id: number) => {
    if (!inTauri) return;
    try {
      await desktopApi.deleteRecentTranscript(id);
      setRecentTranscripts(await desktopApi.listRecentTranscripts());
    } catch (err) {
      setRecentMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleClearRecent = async () => {
    if (!inTauri) return;
    try {
      await desktopApi.clearRecentTranscripts();
      setRecentTranscripts([]);
      setRecentMessage("Recent transcripts cleared.");
    } catch (err) {
      setRecentMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleToggleRecording = async () => {
    if (!inTauri) return;
    setEngineError(null);
    try {
      if (activeOpId) {
        await desktopApi.stopRecording();
        setActiveOpId(null);
      } else {
        const opId = await desktopApi.startRecording();
        setActiveOpId(opId);
      }
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCancelRecording = async () => {
    if (!inTauri || !activeOpId) return;
    try {
      await desktopApi.cancelOperation(activeOpId);
      setActiveOpId(null);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveTranscriptionPrefs = async (
    nextProvider = transcriptionProvider,
    nextSpoken = spokenLanguage,
    nextOutput = outputLanguage,
  ) => {
    setTranscriptionProvider(nextProvider);
    setSpokenLanguage(nextSpoken);
    setOutputLanguage(nextOutput);
    setSttMessage(null);
    if (!inTauri) return;
    try {
      await desktopApi.setTranscriptionPreferences(nextProvider, nextSpoken, nextOutput);
    } catch (err) {
      setSttMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleRefreshModels = async () => {
    if (!inTauri) return;
    try {
      setModelCatalog(await desktopApi.listModels());
    } catch (err) {
      setSttMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDownloadModel = async (modelId: string) => {
    if (!inTauri) return;
    setSttMessage(`Downloading '${modelId}' with your consent…`);
    try {
      await desktopApi.downloadModel(modelId, true);
    } catch (err) {
      setSttMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDeleteModel = async (modelId: string) => {
    if (!inTauri) return;
    try {
      await desktopApi.deleteModel(modelId);
      setSttMessage(`Deleted model '${modelId}'.`);
      await handleRefreshModels();
    } catch (err) {
      setSttMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveEnhancementPrefs = async (
    nextEnabled = enhancementEnabled,
    nextPrimary = primaryEnhProvider,
    nextFallback = fallbackEnhProvider,
  ) => {
    setEnhancementEnabled(nextEnabled);
    setPrimaryEnhProvider(nextPrimary);
    setFallbackEnhProvider(nextFallback);
    if (!inTauri) return;
    try {
      await desktopApi.setEnhancementPreferences(
        nextEnabled,
        nextPrimary,
        nextFallback || null,
      );
    } catch (err) {
      setAiMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveApiKey = async (providerId: string) => {
    const val = (apiKeyDraft[providerId] ?? "").trim();
    if (!val) return;
    if (!inTauri) {
      setAiMessage("API keys are stored only in OS Keychain / Credential Manager inside the desktop app.");
      return;
    }
    try {
      await desktopApi.setProviderApiKey(providerId, val);
      setSavedKeyFlags((prev) => ({ ...prev, [providerId]: true }));
      setApiKeyDraft((prev) => ({ ...prev, [providerId]: "" }));
      if (providerId === "groq" || providerId === "groq_whisper") {
        setTranscriptionProvider("groq_whisper");
        setAiMessage("Saved Groq API key in OS secure storage and switched transcription to Groq Whisper.");
      } else if (providerId === "openai" || providerId === "openai_whisper") {
        setTranscriptionProvider("openai_whisper");
        setAiMessage("Saved OpenAI API key in OS secure storage and switched transcription to OpenAI Whisper.");
      } else {
        setAiMessage(`Saved API key for '${providerId}' in OS secure storage.`);
      }
    } catch (err) {
      setAiMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDeleteApiKey = async (providerId: string) => {
    if (!inTauri) return;
    try {
      await desktopApi.deleteProviderApiKey(providerId);
      setSavedKeyFlags((prev) => ({ ...prev, [providerId]: false }));
      setAiMessage(`Removed API key for '${providerId}'.`);
    } catch (err) {
      setAiMessage(err instanceof Error ? err.message : String(err));
    }
  };

  const handleUpdateWidgetPrefs = async (patch: Partial<WidgetPreferences>) => {
    const next = { ...widgetPrefs, ...patch };
    setWidgetPrefs(next);
    if (!inTauri) return;
    try {
      await desktopApi.setWidgetPreferences(next);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveAppMappings = async (next: AppModeMapping[]) => {
    setAppMappings(next);
    if (!inTauri) return;
    try {
      await desktopApi.setAppMappings(next);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleDetectCurrentApp = async () => {
    if (!inTauri) return;
    try {
      setDetectedApp(await desktopApi.getActiveAppContext());
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSavePrivacy = async (
    nextMode = historyMode,
    nextDays = retentionDays,
    nextAnalytics = analyticsOptIn,
    nextLogs = diagnosticLogging,
  ) => {
    setHistoryMode(nextMode);
    setRetentionDays(nextDays);
    setAnalyticsOptIn(nextAnalytics);
    setDiagnosticLogging(nextLogs);
    if (!inTauri) return;
    try {
      await desktopApi.setPrivacyPreferences(nextMode, nextDays, nextAnalytics, nextLogs);
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleRefreshHistory = async (query = historySearch) => {
    if (!inTauri) return;
    try {
      setHistoryEntries(await desktopApi.listHistory(query));
    } catch (err) {
      setEngineError(err instanceof Error ? err.message : String(err));
    }
  };

  if (showOnboarding) {
    return (
      <Onboarding
        onComplete={() => setShowOnboarding(false)}
        onCancel={() => setShowOnboarding(false)}
      />
    );
  }

  const statusBadge = (() => {
    if (!inTauri) {
      return {
        label: "Browser Preview",
        tone: "border-[var(--jy-border)] text-[var(--jy-text-secondary)] bg-[var(--jy-secondary)]/60",
      };
    }
    const state = engineStatus?.state ?? "starting";
    if (state === "ready") {
      return {
        label: "Ready to dictate",
        tone: "border-[var(--jy-status-success)]/35 text-[var(--jy-status-success)] bg-[var(--jy-status-success)]/10",
      };
    }
    if (state === "crashed") {
      return {
        label: "Needs restart",
        tone: "border-[var(--jy-status-error)]/35 text-[var(--jy-status-error)] bg-[var(--jy-status-error)]/10",
      };
    }
    if (state === "stopped") {
      return {
        label: "Paused",
        tone: "border-[var(--jy-status-warning)]/35 text-[var(--jy-status-warning)] bg-[var(--jy-status-warning)]/10",
      };
    }
    return {
      label: "Starting…",
      tone: "border-[var(--jy-status-warning)]/35 text-[var(--jy-status-warning)] bg-[var(--jy-status-warning)]/10",
    };
  })();

  const engineNeedsRestart =
    inTauri &&
    Boolean(engineError || engineStatus?.state === "crashed" || engineStatus?.state === "stopped");

  return (
    <div className="min-h-full flex flex-col md:flex-row bg-[var(--jy-bg)] text-[var(--jy-text-primary)]">
      {/* Sidebar */}
      <aside
        aria-label="Settings navigation"
        className="w-full md:w-60 shrink-0 border-b md:border-b-0 md:border-r border-[var(--jy-border-subtle)] bg-[var(--jy-surface)] px-4 py-5 flex flex-col justify-between gap-6"
      >
        <div className="space-y-5">
          <div className="space-y-1 px-2">
            <JusYapLogo inverted={resolvedTheme === "dark"} />
            <p className="text-[11px] text-[var(--jy-text-muted)] pl-[38px]">
              Stop typing. Start yapping.
            </p>
          </div>

          <nav className="flex md:flex-col gap-1 overflow-x-auto md:overflow-visible pb-1 md:pb-0">
            {NAV_ITEMS.map((item) => {
              const active = section === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setSection(item.id)}
                  aria-current={active ? "page" : undefined}
                  className={`flex items-center justify-between gap-2 whitespace-nowrap rounded-[var(--jy-radius-sm)] px-3 py-2 text-left text-xs font-medium transition-colors cursor-pointer ${
                    active
                      ? "bg-[var(--jy-accent-soft)] text-[var(--jy-text-primary)] border border-[var(--jy-border)]"
                      : "text-[var(--jy-text-secondary)] hover:bg-[var(--jy-secondary)]/55 hover:text-[var(--jy-text-primary)] border border-transparent"
                  }`}
                >
                  <span>{item.label}</span>
                  {item.phase ? (
                    <span className="font-code text-[10px] text-[var(--jy-text-muted)]">
                      {item.phase}
                    </span>
                  ) : null}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="hidden md:block space-y-2 px-2 pt-3 border-t border-[var(--jy-border-subtle)]">
          <span
            className={`inline-flex items-center rounded-[var(--jy-radius-pill)] border px-2.5 py-0.5 text-[11px] font-medium ${statusBadge.tone}`}
          >
            {statusBadge.label}
          </span>
          <p className="text-[10px] text-[var(--jy-text-muted)]">
            {appInfo?.version ? `v${appInfo.version}` : "Desktop"} · {resolvedTheme === "dark" ? "Dark" : "Light"}
          </p>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 px-6 py-8 md:px-10 md:py-10 overflow-y-auto">
        <div className="mx-auto max-w-2xl space-y-6">
          <header className="space-y-1">
            <h1 className="text-2xl font-semibold tracking-tight text-[var(--jy-text-primary)]">
              {NAV_ITEMS.find((i) => i.id === section)?.label}
            </h1>
            <p className="text-xs text-[var(--jy-text-secondary)]">
              Just yap. We&apos;ll handle the typing.
            </p>
          </header>

          {availableUpdate?.available && !updateDismissed ? (
            <div
              role="status"
              className="rounded-[var(--jy-radius-md)] border border-[var(--jy-accent-dark)]/45 bg-[var(--jy-accent-soft)] px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs"
            >
              <div className="space-y-0.5 min-w-0">
                <p className="font-semibold text-[var(--jy-text-primary)]">
                  JusYap v{availableUpdate.version} is available
                </p>
                <p className="text-[11px] text-[var(--jy-text-secondary)]">
                  {updateInstalling
                    ? `Downloading & verifying signed update… ${updateProgress?.percent ?? 0}%`
                    : "Verified update replaces the old version cleanly and keeps all settings, keys, and dictionary."}
                </p>
                {updateInstalling && updateProgress ? (
                  <div className="h-1.5 w-48 rounded-full bg-[var(--jy-border)] overflow-hidden mt-1.5">
                    <div
                      className="h-full bg-[var(--jy-accent-dark)] transition-all"
                      style={{ width: `${Math.max(4, updateProgress.percent)}%` }}
                    />
                  </div>
                ) : null}
                {updateError ? (
                  <p className="text-[11px] text-[var(--jy-status-error)] pt-0.5">{updateError}</p>
                ) : null}
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  disabled={updateInstalling}
                  onClick={() => void handleInstallUpdate()}
                  className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1.5 text-[11px] font-medium hover:opacity-90 disabled:opacity-50 cursor-pointer"
                >
                  {updateInstalling ? "Updating…" : "Update now"}
                </button>
                {!updateInstalling ? (
                  <button
                    type="button"
                    onClick={() => setUpdateDismissed(true)}
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-2.5 py-1.5 text-[11px] text-[var(--jy-text-secondary)] hover:text-[var(--jy-text-primary)] cursor-pointer"
                  >
                    Later
                  </button>
                ) : null}
              </div>
            </div>
          ) : null}

          {section === "general" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-3" aria-labelledby="engine-heading">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="space-y-0.5">
                    <h2 id="engine-heading" className="text-sm font-semibold">
                      Status
                    </h2>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      {!inTauri
                        ? "Opened in browser preview. Run the desktop app to dictate everywhere."
                        : engineNeedsRestart
                          ? "Voice engine needs a quick restart to resume dictation."
                          : engineStatus?.state === "ready"
                            ? `Press ${shortcutAccel} anywhere to start yapping.`
                            : "Getting your voice engine ready…"}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <span
                      className={`rounded-[var(--jy-radius-pill)] border px-2.5 py-0.5 text-[11px] font-medium ${statusBadge.tone}`}
                    >
                      {statusBadge.label}
                    </span>
                    {engineNeedsRestart ? (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void handleRestartEngine()}
                        className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1.5 text-xs font-medium hover:opacity-90 disabled:opacity-50 cursor-pointer"
                      >
                        Restart
                      </button>
                    ) : null}
                  </div>
                </div>

                {engineError ? (
                  <p
                    role="alert"
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
                  >
                    {engineError}
                  </p>
                ) : null}
              </section>

              <section className="jy-card p-5 flex flex-wrap items-center justify-between gap-4" aria-labelledby="mode-heading">
                <div className="space-y-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <h2 id="mode-heading" className="text-sm font-semibold">
                      Default Writing Mode
                    </h2>
                    <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-accent-soft)] px-2.5 py-0.5 text-[11px] font-semibold capitalize text-[var(--jy-accent-dark)]">
                      {WRITING_MODE_OPTIONS.find((o) => o.value === writingMode)?.label ?? writingMode}
                    </span>
                  </div>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Single unified setting — synced with Writing and the system tray menu.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setSection("writing")}
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs font-medium text-[var(--jy-text-primary)] hover:bg-[var(--jy-secondary)]/55 cursor-pointer shrink-0"
                >
                  Change in Writing →
                </button>
              </section>

              <section className="jy-card p-5 flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-sm font-semibold">Keep running in system tray</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Closing this window hides JusYap to the tray instead of quitting the engine.
                  </p>
                </div>
                <label className="inline-flex items-center gap-2 text-xs font-medium cursor-pointer">
                  <input
                    type="checkbox"
                    checked={minimizeToTray}
                    onChange={(e) => void handleMinimizeToTrayToggle(e.target.checked)}
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                  <span>{minimizeToTray ? "On" : "Off"}</span>
                </label>
              </section>

              <section className="jy-card p-5 flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-sm font-semibold">Guided Setup</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Revisit the 10-step onboarding walkthrough anytime.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setShowOnboarding(true)}
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3.5 py-1.5 text-xs font-medium cursor-pointer"
                >
                  Open Guide
                </button>
              </section>
            </div>
          )}

          {section === "voice" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-sm font-semibold">Microphone</h2>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      In-memory PCM16 capture (16 kHz mono). Audio is never saved to disk.
                    </p>
                  </div>
                  {inTauri ? (
                    <button
                      type="button"
                      onClick={() => void handleRefreshDevices()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
                    >
                      Refresh Devices
                    </button>
                  ) : null}
                </div>

                <label className="block space-y-1.5 text-xs">
                  <span className="font-medium text-[var(--jy-text-secondary)]">Input device</span>
                  <select
                    value={selectedDeviceId}
                    onChange={(e) => void handleDeviceSelect(e.target.value)}
                    disabled={!inTauri}
                    className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs text-[var(--jy-text-primary)] disabled:opacity-60"
                  >
                    <option value="">System Default Microphone</option>
                    {devices.map((d) => (
                      <option key={d.device_id} value={d.device_id}>
                        {d.name} ({d.sample_rate_hz} Hz)
                      </option>
                    ))}
                  </select>
                </label>

                <div className="flex flex-wrap items-center gap-2 pt-1">
                  {inTauri ? (
                    <>
                      <button
                        type="button"
                        onClick={() => void handleToggleRecording()}
                        className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3.5 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
                      >
                        {activeOpId ? "Stop & Transcribe" : "Start Recording"}
                      </button>
                      {activeOpId ? (
                        <button
                          type="button"
                          onClick={() => void handleCancelRecording()}
                          className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3.5 py-1.5 text-xs font-medium text-[var(--jy-status-error)] cursor-pointer"
                        >
                          Cancel & Discard
                        </button>
                      ) : null}
                    </>
                  ) : (
                    <p className="text-xs text-[var(--jy-text-muted)]">
                      Open inside Tauri desktop app to capture real microphone audio.
                    </p>
                  )}
                </div>
                {engineError ? (
                  <p
                    role="alert"
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
                  >
                    {engineError}
                  </p>
                ) : null}
                {lastTranscript ? (
                  <div className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-success)]/35 bg-[var(--jy-status-success)]/10 px-3 py-2 text-xs space-y-1">
                    <p className="font-medium text-[var(--jy-status-success)]">Last transcript</p>
                    <p className="text-[var(--jy-text-primary)]">{lastTranscript}</p>
                  </div>
                ) : null}
              </section>

              <section className="jy-card p-5 space-y-3">
                <h2 className="text-sm font-semibold">Text Insertion Behavior</h2>
                <div className="grid gap-2 sm:grid-cols-3">
                  {(
                    [
                      { value: "auto_insert", label: "Auto-insert" },
                      { value: "preview_before_insert", label: "Preview first" },
                      { value: "clipboard_only", label: "Clipboard only" },
                    ] as const
                  ).map((opt) => {
                    const active = insertionBehavior === opt.value;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        aria-pressed={active}
                        onClick={() => void handleInsertionBehavior(opt.value)}
                        className={`rounded-[var(--jy-radius-sm)] border px-3 py-2 text-xs font-medium cursor-pointer ${
                          active
                            ? "border-[var(--jy-accent-dark)] bg-[var(--jy-accent-soft)]"
                            : "border-[var(--jy-border-subtle)] bg-[var(--jy-bg)]/50 hover:border-[var(--jy-border)]"
                        }`}
                      >
                        {opt.label}
                      </button>
                    );
                  })}
                </div>
              </section>
            </div>
          )}

          {section === "recent" && (
            <section className="jy-card p-5 space-y-4">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div>
                  <h2 className="text-sm font-semibold">Recent Transcripts (Last 10)</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Saved locally in SQLite across restarts — audio and API keys are never stored.
                    Press <code className="font-code">{pasteLastAccel}</code> anywhere to paste the latest one.
                  </p>
                </div>
                <div className="flex flex-wrap gap-2">
                  {recentTranscripts.length > 0 && inTauri ? (
                    <button
                      type="button"
                      onClick={() => void handlePasteRecent(recentTranscripts[0].final_text)}
                      className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
                    >
                      Paste Latest
                    </button>
                  ) : null}
                  {recentTranscripts.length > 0 && inTauri ? (
                    <button
                      type="button"
                      onClick={() => void handleClearRecent()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3 py-1.5 text-xs text-[var(--jy-status-error)] cursor-pointer"
                    >
                      Clear All
                    </button>
                  ) : null}
                </div>
              </div>

              {recentMessage ? (
                <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs text-[var(--jy-text-secondary)]">
                  {recentMessage}
                </p>
              ) : null}

              {recentTranscripts.length > 0 ? (
                <ul className="divide-y divide-[var(--jy-border-subtle)]">
                  {recentTranscripts.map((entry, idx) => (
                    <li key={entry.id} className="py-3 space-y-1.5">
                      <div className="flex items-start justify-between gap-3">
                        <p className="text-xs text-[var(--jy-text-primary)] whitespace-pre-wrap break-words">
                          {entry.final_text}
                        </p>
                        <div className="flex items-center gap-2 shrink-0 text-[11px]">
                          <button
                            type="button"
                            onClick={() => void handleCopyRecent(entry.final_text)}
                            className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-2.5 py-1 font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
                          >
                            Copy
                          </button>
                          {inTauri ? (
                            <button
                              type="button"
                              onClick={() => void handlePasteRecent(entry.final_text)}
                              className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-2.5 py-1 font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
                            >
                              Paste
                            </button>
                          ) : null}
                          {inTauri ? (
                            <button
                              type="button"
                              onClick={() => void handleDeleteRecent(entry.id)}
                              className="text-[var(--jy-status-error)] hover:underline cursor-pointer"
                            >
                              Delete
                            </button>
                          ) : null}
                        </div>
                      </div>
                      <div className="flex flex-wrap items-center gap-2 text-[10px] text-[var(--jy-text-muted)]">
                        {idx === 0 ? (
                          <span className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] px-2 py-0.5 text-[var(--jy-accent-dark)] font-medium">
                            Latest
                          </span>
                        ) : null}
                        {entry.writing_mode ? (
                          <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2 py-0.5 capitalize">
                            {entry.writing_mode}
                          </span>
                        ) : null}
                        <span>{new Date(entry.created_at_ms).toLocaleString()}</span>
                      </div>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3.5 py-4 text-xs text-[var(--jy-text-muted)]">
                  No recent transcripts yet. Dictate with your global shortcut and your last 10 transcripts will appear here automatically.
                </p>
              )}
            </section>
          )}

          {section === "shortcuts" && (
            <div className="space-y-5">
            <section className="jy-card p-5 space-y-4">
              <div>
                <h2 className="text-sm font-semibold">Global Dictation Shortcut</h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Triggers recording from any desktop application.
                </p>
              </div>

              <label className="block space-y-1.5 text-xs">
                <span className="font-medium text-[var(--jy-text-secondary)]">Accelerator</span>
                <input
                  type="text"
                  value={shortcutAccel}
                  onChange={(e) => setShortcutAccel(e.target.value)}
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 font-code text-xs"
                />
              </label>

              <div className="flex flex-wrap gap-1.5">
                {["Control+Alt+Space", "Control+Shift+D", "Control+Shift+Space"].map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setShortcutAccel(preset)}
                    className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2.5 py-0.5 font-code text-[11px] text-[var(--jy-text-secondary)] hover:border-[var(--jy-border)] cursor-pointer"
                  >
                    {preset}
                  </button>
                ))}
              </div>

              <fieldset className="space-y-2">
                <legend className="text-xs font-medium text-[var(--jy-text-secondary)]">
                  Recording mode
                </legend>
                <div className="inline-flex rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-bg)] p-1">
                  {(["toggle", "hold"] as const).map((m) => (
                    <button
                      key={m}
                      type="button"
                      aria-pressed={recordingMode === m}
                      onClick={() => setRecordingMode(m)}
                      className={`rounded-[var(--jy-radius-pill)] px-4 py-1.5 text-xs font-medium cursor-pointer ${
                        recordingMode === m
                          ? "bg-[var(--jy-text-primary)] text-[var(--jy-surface)]"
                          : "text-[var(--jy-text-secondary)] hover:text-[var(--jy-text-primary)]"
                      }`}
                    >
                      {m === "toggle" ? "Toggle-to-speak" : "Hold-to-speak"}
                    </button>
                  ))}
                </div>
              </fieldset>

              <div className="flex flex-wrap items-center gap-3">
                <button
                  type="button"
                  onClick={() => void handleSaveShortcut()}
                  className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-4 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
                >
                  Save Shortcut
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setShortcutAccel("Control+Shift+Space");
                    setRecordingMode("toggle");
                    setShortcutMessage(null);
                  }}
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3.5 py-1.5 text-xs font-medium cursor-pointer"
                >
                  Restore Default
                </button>
              </div>
              {shortcutMessage ? (
                <p className="text-xs text-[var(--jy-text-secondary)]">{shortcutMessage}</p>
              ) : null}
            </section>

            <section className="jy-card p-5 space-y-4">
              <div>
                <h2 className="text-sm font-semibold">Paste Last Transcript Shortcut</h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Pastes your most recent transcript directly at the cursor — or copies it to the
                  clipboard if no editable window is focused.
                </p>
              </div>

              <label className="block space-y-1.5 text-xs">
                <span className="font-medium text-[var(--jy-text-secondary)]">
                  Paste-last accelerator
                </span>
                <input
                  type="text"
                  value={pasteLastAccel}
                  onChange={(e) => setPasteLastAccel(e.target.value)}
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 font-code text-xs"
                />
              </label>

              <div className="flex flex-wrap gap-1.5">
                {["Control+Alt+V", "Control+Shift+V"].map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setPasteLastAccel(preset)}
                    className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2.5 py-0.5 font-code text-[11px] text-[var(--jy-text-secondary)] hover:border-[var(--jy-border)] cursor-pointer"
                  >
                    {preset}
                  </button>
                ))}
              </div>

              <div className="flex flex-wrap items-center gap-3">
                <button
                  type="button"
                  onClick={() => void handleSavePasteLastShortcut()}
                  className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-4 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
                >
                  Save Paste Shortcut
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setPasteLastAccel("Control+Alt+V");
                    setPasteLastMessage(null);
                  }}
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3.5 py-1.5 text-xs font-medium cursor-pointer"
                >
                  Restore Default
                </button>
              </div>
              {pasteLastMessage ? (
                <p className="text-xs text-[var(--jy-text-secondary)]">{pasteLastMessage}</p>
              ) : null}
            </section>

            <section className="jy-card p-5 space-y-4">
              <div>
                <h2 className="text-sm font-semibold">Transform Selected Text Shortcut</h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Captures selected text in any app, lets you speak (or type) an instruction,
                  previews the result, and replaces only when you approve.
                </p>
              </div>

              <label className="block space-y-1.5 text-xs">
                <span className="font-medium text-[var(--jy-text-secondary)]">
                  Transform accelerator
                </span>
                <input
                  type="text"
                  value={transformAccel}
                  onChange={(e) => setTransformAccel(e.target.value)}
                  className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 font-code text-xs"
                />
              </label>

              <div className="flex flex-wrap gap-1.5">
                {["Control+Alt+T", "Control+Shift+E"].map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setTransformAccel(preset)}
                    className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-2.5 py-0.5 font-code text-[11px] text-[var(--jy-text-secondary)] hover:border-[var(--jy-border)] cursor-pointer"
                  >
                    {preset}
                  </button>
                ))}
              </div>

              <div className="flex flex-wrap items-center gap-3">
                <button
                  type="button"
                  onClick={() => void handleSaveTransformShortcut()}
                  className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-4 py-1.5 text-xs font-medium hover:opacity-90 cursor-pointer"
                >
                  Save Transform Shortcut
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setTransformAccel("Control+Alt+T");
                    setTransformShortcutMessage(null);
                  }}
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3.5 py-1.5 text-xs font-medium cursor-pointer"
                >
                  Restore Default
                </button>
              </div>
              {transformShortcutMessage ? (
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  {transformShortcutMessage}
                </p>
              ) : null}
            </section>
            </div>
          )}

          {section === "transcription" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Transcription Provider</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    No silent cloud fallback. Choose local or cloud explicitly.
                  </p>
                </div>

                {(() => {
                  const fasterWhisperAvailable = Boolean(
                    modelCatalog?.providers?.some(
                      (mp) => mp.provider_id === "faster_whisper" && mp.available,
                    ),
                  );
                  const visibleProviders = PROVIDER_FALLBACK_OPTIONS.filter(
                    (p) =>
                      p.id !== "faster_whisper" ||
                      fasterWhisperAvailable ||
                      transcriptionProvider === "faster_whisper",
                  );
                  return (
                    <div
                      className={`grid gap-2 ${
                        visibleProviders.length === 3 ? "sm:grid-cols-3" : "sm:grid-cols-2"
                      }`}
                    >
                      {visibleProviders.map((p) => {
                        const active = transcriptionProvider === p.id;
                        return (
                          <button
                            key={p.id}
                            type="button"
                            aria-pressed={active}
                            onClick={() => void handleSaveTranscriptionPrefs(p.id)}
                            className={`rounded-[var(--jy-radius-sm)] border p-3 text-left cursor-pointer ${
                              active
                                ? "border-[var(--jy-accent-dark)] bg-[var(--jy-accent-soft)]"
                                : "border-[var(--jy-border-subtle)] bg-[var(--jy-bg)]/50 hover:border-[var(--jy-border)]"
                            }`}
                          >
                            <div className="flex items-center justify-between gap-2">
                              <span className="text-xs font-semibold">{p.label}</span>
                              <span className="font-code text-[10px] uppercase text-[var(--jy-text-muted)]">
                                {p.kind}
                              </span>
                            </div>
                            <p className="text-[11px] text-[var(--jy-text-secondary)] mt-0.5">
                              {p.privacy}
                            </p>
                          </button>
                        );
                      })}
                    </div>
                  );
                })()}
              </section>

              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Languages</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Spoken and output languages are independent (e.g., Hindi/English → English).
                  </p>
                </div>
                <div className="grid gap-4 sm:grid-cols-2 text-xs">
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">
                      Spoken language
                    </span>
                    <select
                      value={spokenLanguage}
                      onChange={(e) =>
                        void handleSaveTranscriptionPrefs(
                          transcriptionProvider,
                          e.target.value,
                          outputLanguage,
                        )
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      {LANGUAGE_OPTIONS.map((l) => (
                        <option key={l.value} value={l.value}>
                          {l.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">
                      Output language
                    </span>
                    <select
                      value={outputLanguage}
                      onChange={(e) =>
                        void handleSaveTranscriptionPrefs(
                          transcriptionProvider,
                          spokenLanguage,
                          e.target.value,
                        )
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      {LANGUAGE_OPTIONS.map((l) => (
                        <option key={l.value} value={l.value}>
                          {l.label}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              </section>

              <section className="jy-card p-5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <h2 className="text-sm font-semibold">TinyASR Packs</h2>
                      <span className="font-code text-[10px] uppercase text-[var(--jy-text-muted)] border border-[var(--jy-border-subtle)] rounded-[var(--jy-radius-pill)] px-2 py-0.5">
                        LOCAL
                      </span>
                    </div>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      No API key required. On-device live streaming + second-pass refinement (~30–37 MB per pack, Apache-2.0).
                    </p>
                  </div>
                  {inTauri ? (
                    <button
                      type="button"
                      onClick={() => void desktopApi.tinyasrStatus().then(setTinyasrStatus).catch(() => {})}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium cursor-pointer"
                    >
                      Refresh
                    </button>
                  ) : null}
                </div>

                {tinyasrStatus ? (
                  <ul className="divide-y divide-[var(--jy-border-subtle)] text-xs">
                    {tinyasrStatus.packs.map((pack) => (
                      <li key={pack.pack_id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                        <div className="space-y-0.5">
                          <div className="flex items-center gap-2">
                            <span className="font-semibold">{pack.display_name}</span>
                            {pack.recommended ? (
                              <span className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] font-medium">
                                Recommended
                              </span>
                            ) : null}
                            <span className="font-code text-[10px] text-[var(--jy-text-muted)]">
                              {pack.license}
                            </span>
                            {pack.installed && pack.disk_bytes ? (
                              <span className="font-code text-[10px] text-[var(--jy-status-success)]">
                                Installed ({Math.round(pack.disk_bytes / 1_048_576)} MB)
                              </span>
                            ) : null}
                          </div>
                          <p className="text-[11px] text-[var(--jy-text-secondary)]">
                            {pack.description}
                          </p>
                        </div>
                        <div className="flex items-center gap-2">
                          {pack.installed ? (
                            <>
                              <button
                                type="button"
                                onClick={() => {
                                  setTinyasrError(null);
                                  void handleSaveTranscriptionPrefs("tinyasr");
                                  setTinyasrMessage(
                                    `TinyASR active (${pack.display_name}). No API key required.`,
                                  );
                                }}
                                className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1 text-[11px] font-medium cursor-pointer"
                              >
                                {transcriptionProvider === "tinyasr" ? "Active" : "Use TinyASR"}
                              </button>
                              <button
                                type="button"
                                onClick={() => {
                                  setTinyasrError(null);
                                  void desktopApi
                                    .tinyasrDeletePack(pack.pack_id)
                                    .then(() => {
                                      setTinyasrMessage(`Deleted TinyASR pack '${pack.pack_id}'.`);
                                      return desktopApi.tinyasrStatus().then(setTinyasrStatus);
                                    })
                                    .catch((err) =>
                                      setTinyasrError(
                                        err instanceof Error ? err.message : String(err),
                                      ),
                                    );
                                }}
                                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3 py-1 text-[11px] text-[var(--jy-status-error)] cursor-pointer"
                              >
                                Delete
                              </button>
                            </>
                          ) : tinyasrDownload?.id === pack.pack_id ? (
                            <div className="flex items-center gap-2">
                              <span className="font-code text-[11px] text-[var(--jy-accent-dark)]">
                                {tinyasrDownload.status === "installing_runtime"
                                  ? "VAD/LID…"
                                  : tinyasrDownload.status === "verifying"
                                    ? "Verifying…"
                                    : `${tinyasrDownload.percent}%`}
                              </span>
                              <button
                                type="button"
                                onClick={() => void desktopApi.tinyasrCancelDownload(pack.pack_id)}
                                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1 text-[11px] cursor-pointer"
                              >
                                Cancel
                              </button>
                            </div>
                          ) : (
                            <button
                              type="button"
                              onClick={() => {
                                setTinyasrError(null);
                                setTinyasrMessage(`Downloading '${pack.pack_id}' with your consent…`);
                                void desktopApi.tinyasrDownloadPack(pack.pack_id, true).catch((err) => {
                                  setTinyasrDownload(null);
                                  setTinyasrError(
                                    err instanceof Error ? err.message : String(err),
                                  );
                                });
                              }}
                              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1 text-[11px] font-medium cursor-pointer"
                            >
                              Download (~{Math.round(pack.size_bytes / 1_048_576)} MB)
                            </button>
                          )}
                        </div>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-xs text-[var(--jy-text-muted)]">
                    TinyASR packs download on demand inside the desktop app. No weights are bundled in the installer.
                  </p>
                )}

                {tinyasrError ? (
                  <div
                    role="alert"
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 bg-[var(--jy-status-error)]/10 px-3 py-2 text-[11px] text-[var(--jy-status-error)]"
                  >
                    {tinyasrError}
                  </div>
                ) : null}
                {tinyasrMessage ? (
                  <p className="text-[11px] text-[var(--jy-text-secondary)]">{tinyasrMessage}</p>
                ) : null}
                <p className="text-[10px] text-[var(--jy-text-muted)]">
                  TinyASR &amp; models: Apache-2.0 · Silero VAD: MIT · Training corpus: ESPnet YODAS v3 (CC BY 3.0). Single language per recording (no mixed-language code-switching yet).
                </p>
              </section>

              <section className="jy-card p-5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-sm font-semibold">Local Models</h2>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      Downloaded only with explicit consent. OpenAI Whisper weights use the MIT license.
                    </p>
                  </div>
                  {inTauri ? (
                    <button
                      type="button"
                      onClick={() => void handleRefreshModels()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium cursor-pointer"
                    >
                      Refresh
                    </button>
                  ) : null}
                </div>

                {modelCatalog ? (
                  <ul className="divide-y divide-[var(--jy-border-subtle)] text-xs">
                    {modelCatalog.models.map((m) => (
                      <li key={m.model_id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                        <div className="space-y-0.5">
                          <div className="flex items-center gap-2">
                            <span className="font-semibold">{m.display_name}</span>
                            {m.recommended ? (
                              <span className="rounded-[var(--jy-radius-pill)] bg-[var(--jy-accent-soft)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] font-medium">
                                Recommended
                              </span>
                            ) : null}
                            <span className="font-code text-[10px] text-[var(--jy-text-muted)]">
                              {m.license_id}
                            </span>
                          </div>
                          <p className="text-[11px] text-[var(--jy-text-secondary)]">
                            {m.description}
                          </p>
                        </div>
                        <div className="flex items-center gap-2">
                          {m.installed ? (
                            <>
                              <button
                                type="button"
                                onClick={() => {
                                  setDownloadError(null);
                                  setSttMessage(`Loading '${m.model_id}'…`);
                                  void desktopApi
                                    .loadModel(m.model_id)
                                    .then((res) => {
                                      const nextProvider =
                                        typeof res.provider_id === "string" && res.provider_id
                                          ? res.provider_id
                                          : "whisper_cpp";
                                      setTranscriptionProvider(nextProvider);
                                      void desktopApi.setTranscriptionPreferences(
                                        nextProvider,
                                        spokenLanguage,
                                        outputLanguage,
                                      );
                                      setSttMessage(
                                        `Active offline model: '${m.model_id}' (${nextProvider}).`,
                                      );
                                    })
                                    .catch((err) =>
                                      setDownloadError(
                                        err instanceof Error ? err.message : String(err),
                                      ),
                                    );
                                }}
                                className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1 text-[11px] font-medium cursor-pointer"
                              >
                                Use Model
                              </button>
                              <button
                                type="button"
                                onClick={() => void handleDeleteModel(m.model_id)}
                                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3 py-1 text-[11px] text-[var(--jy-status-error)] cursor-pointer"
                              >
                                Delete
                              </button>
                            </>
                          ) : downloadingModel?.id === m.model_id ? (
                            <div className="flex items-center gap-2">
                              <span className="font-code text-[11px] text-[var(--jy-accent-dark)]">
                                {downloadingModel.status === "installing_runtime"
                                  ? "Runtime…"
                                  : `${downloadingModel.percent}%`}
                              </span>
                              <button
                                type="button"
                                onClick={() => void desktopApi.cancelModelDownload(m.model_id)}
                                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1 text-[11px] cursor-pointer"
                              >
                                Cancel
                              </button>
                            </div>
                          ) : (
                            <button
                              type="button"
                              disabled={downloadingModel !== null}
                              onClick={() => {
                                setDownloadError(null);
                                void handleDownloadModel(m.model_id);
                              }}
                              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1 text-[11px] font-medium disabled:opacity-45 cursor-pointer"
                            >
                              Download (~{Math.round(m.size_bytes / 1_000_000)} MB)
                            </button>
                          )}
                        </div>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="text-xs text-[var(--jy-text-muted)]">
                    Launch inside Tauri desktop app to inspect hardware RAM, free disk space, and download local models with consent.
                  </p>
                )}

                {sttMessage ? (
                  <p className="text-xs text-[var(--jy-text-secondary)]">{sttMessage}</p>
                ) : null}
                {downloadError ? (
                  <p
                    role="alert"
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
                  >
                    {downloadError}
                  </p>
                ) : null}
              </section>
            </div>
          )}

          {section === "ai-models" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Primary & Explicit Fallback Provider</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Fallback runs only if you explicitly choose one. API keys live strictly in OS secure storage.
                  </p>
                </div>
                <div className="grid gap-4 sm:grid-cols-2 text-xs">
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Primary provider</span>
                    <select
                      value={primaryEnhProvider}
                      onChange={(e) =>
                        void handleSaveEnhancementPrefs(enhancementEnabled, e.target.value, fallbackEnhProvider)
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      {AI_PROVIDERS_UI.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Explicit fallback</span>
                    <select
                      value={fallbackEnhProvider}
                      onChange={(e) =>
                        void handleSaveEnhancementPrefs(enhancementEnabled, primaryEnhProvider, e.target.value)
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="">None (never fallback silently)</option>
                      {AI_PROVIDERS_UI.filter((p) => p.id !== primaryEnhProvider).map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.label}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              </section>

              <section className="jy-card p-5 space-y-3">
                <h2 className="text-sm font-semibold">Providers & Credentials (BYOK)</h2>
                <ul className="divide-y divide-[var(--jy-border-subtle)] text-xs">
                  {AI_PROVIDERS_UI.map((p) => {
                    const hasKey = Boolean(savedKeyFlags[p.id]);
                    return (
                      <li key={p.id} className="py-3 space-y-2">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <span className="font-semibold">{p.label}</span>
                            <span className="font-code text-[10px] text-[var(--jy-text-muted)] ml-2">
                              {p.recommendedModel}
                            </span>
                            <p className="text-[11px] text-[var(--jy-text-secondary)]">{p.privacy}</p>
                          </div>
                          {p.requiresKey ? (
                            <span
                              className={`rounded-[var(--jy-radius-pill)] border px-2 py-0.5 text-[10px] ${
                                hasKey
                                  ? "border-[var(--jy-status-success)]/35 text-[var(--jy-status-success)]"
                                  : "border-[var(--jy-border)] text-[var(--jy-text-muted)]"
                              }`}
                            >
                              {hasKey ? "Key saved" : "No key"}
                            </span>
                          ) : (
                            <span className="rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] px-2 py-0.5 text-[10px] text-[var(--jy-text-muted)]">
                              Local
                            </span>
                          )}
                        </div>
                        {p.requiresKey ? (
                          <div className="flex gap-2">
                            <input
                              type="password"
                              autoComplete="off"
                              placeholder={`Paste ${p.label} API key`}
                              value={apiKeyDraft[p.id] ?? ""}
                              onChange={(e) =>
                                setApiKeyDraft((prev) => ({ ...prev, [p.id]: e.target.value }))
                              }
                              className="flex-1 rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs"
                            />
                            <button
                              type="button"
                              onClick={() => void handleSaveApiKey(p.id)}
                              className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1.5 text-[11px] font-medium cursor-pointer"
                            >
                              Save
                            </button>
                            {hasKey ? (
                              <button
                                type="button"
                                onClick={() => void handleDeleteApiKey(p.id)}
                                className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3 py-1.5 text-[11px] text-[var(--jy-status-error)] cursor-pointer"
                              >
                                Remove
                              </button>
                            ) : null}
                          </div>
                        ) : null}
                      </li>
                    );
                  })}
                </ul>
                {aiMessage ? (
                  <p className="text-xs text-[var(--jy-text-secondary)]">{aiMessage}</p>
                ) : null}
              </section>
            </div>
          )}

          {section === "writing" && (
            <div className="space-y-5">
              <section className="jy-card p-5 flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-sm font-semibold">Enable AI Text Enhancement</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    When disabled, raw transcripts are inserted directly. Original text is always preserved on failure.
                  </p>
                </div>
                <label className="inline-flex items-center gap-2 text-xs font-medium cursor-pointer">
                  <input
                    type="checkbox"
                    checked={enhancementEnabled}
                    onChange={(e) =>
                      void handleSaveEnhancementPrefs(
                        e.target.checked,
                        primaryEnhProvider,
                        fallbackEnhProvider,
                      )
                    }
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                  <span>{enhancementEnabled ? "On" : "Off"}</span>
                </label>
              </section>

              <section className="jy-card p-5 space-y-3" aria-labelledby="writing-default-mode-heading">
                <h2 id="writing-default-mode-heading" className="text-sm font-semibold">
                  Default Writing Mode
                </h2>
                <p className="text-xs text-[var(--jy-text-secondary)]">
                  Used for all apps without a custom override in Applications, and synced with the system tray menu.
                </p>
                <div className="grid gap-2 sm:grid-cols-2">
                  {WRITING_MODE_OPTIONS.map((opt) => {
                    const active = writingMode === opt.value;
                    return (
                      <button
                        key={opt.value}
                        type="button"
                        aria-pressed={active}
                        onClick={() => void handleWritingModeChange(opt.value)}
                        className={`rounded-[var(--jy-radius-sm)] border p-3 text-left cursor-pointer ${
                          active
                            ? "border-[var(--jy-accent-dark)] bg-[var(--jy-accent-soft)]"
                            : "border-[var(--jy-border-subtle)] bg-[var(--jy-bg)]/50 hover:border-[var(--jy-border)]"
                        }`}
                      >
                        <p className="text-xs font-semibold">{opt.label}</p>
                        <p className="text-[11px] text-[var(--jy-text-secondary)] mt-0.5">
                          {opt.summary}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </section>
            </div>
          )}

          {section === "dictionary" && <PersonalDictionary />}

          {section === "applications" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-sm font-semibold">Application Context Mapping</h2>
                    <p className="text-xs text-[var(--jy-text-secondary)]">
                      Automatically selects a writing mode based on the active window or browser title. Unknown apps use your global default.
                    </p>
                  </div>
                  {inTauri ? (
                    <button
                      type="button"
                      onClick={() => void handleDetectCurrentApp()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium cursor-pointer"
                    >
                      Detect Active App
                    </button>
                  ) : null}
                </div>

                {detectedApp ? (
                  <p className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] border border-[var(--jy-border-subtle)] px-3 py-2 text-xs font-code">
                    {detectedApp.app_name} ({detectedApp.app_id})
                    {detectedApp.window_title ? ` — ${detectedApp.window_title}` : ""}
                  </p>
                ) : null}

                <ul className="divide-y divide-[var(--jy-border-subtle)] text-xs">
                  {appMappings.map((m, idx) => (
                    <li key={`${m.pattern}-${idx}`} className="flex flex-wrap items-center justify-between gap-3 py-2.5">
                      <span className="font-medium">{m.pattern}</span>
                      <div className="flex items-center gap-2">
                        <select
                          aria-label={`Writing mode for ${m.pattern}`}
                          value={m.mode}
                          onChange={(e) => {
                            const next = appMappings.map((item, i) =>
                              i === idx ? { ...item, mode: e.target.value as WritingMode } : item,
                            );
                            void handleSaveAppMappings(next);
                          }}
                          className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-2.5 py-1 text-xs"
                        >
                          {WRITING_MODE_OPTIONS.map((opt) => (
                            <option key={opt.value} value={opt.value}>
                              {opt.label}
                            </option>
                          ))}
                        </select>
                        <button
                          type="button"
                          aria-label={`Remove ${m.pattern}`}
                          onClick={() =>
                            void handleSaveAppMappings(appMappings.filter((_, i) => i !== idx))
                          }
                          className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-2.5 py-1 text-[11px] text-[var(--jy-text-secondary)] cursor-pointer"
                        >
                          Remove
                        </button>
                      </div>
                    </li>
                  ))}
                </ul>

                <div className="flex flex-wrap gap-2 pt-2 border-t border-[var(--jy-border-subtle)] text-xs">
                  <input
                    type="text"
                    placeholder="App name or window title (e.g. Obsidian)"
                    value={newAppPattern}
                    onChange={(e) => setNewAppPattern(e.target.value)}
                    className="flex-1 min-w-[180px] rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs"
                  />
                  <select
                    aria-label="New mapping writing mode"
                    value={newAppMode}
                    onChange={(e) => setNewAppMode(e.target.value as WritingMode)}
                    className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-2.5 py-1.5 text-xs"
                  >
                    {WRITING_MODE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>
                  <button
                    type="button"
                    onClick={() => {
                      const trimmed = newAppPattern.trim();
                      if (!trimmed) return;
                      void handleSaveAppMappings([
                        ...appMappings,
                        { pattern: trimmed, mode: newAppMode },
                      ]);
                      setNewAppPattern("");
                    }}
                    className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3.5 py-1.5 text-xs font-medium cursor-pointer"
                  >
                    Add Mapping
                  </button>
                </div>
              </section>
            </div>
          )}

          {section === "appearance" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Theme</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Soft Utility palette with equal design care for Light and Dark modes.
                  </p>
                </div>
                <fieldset
                  aria-label="Theme preference"
                  className="inline-flex rounded-[var(--jy-radius-pill)] border border-[var(--jy-border)] bg-[var(--jy-bg)] p-1"
                >
                  {THEME_OPTIONS.map((option) => {
                    const active = preference === option.value;
                    return (
                      <button
                        key={option.value}
                        type="button"
                        aria-pressed={active}
                        onClick={() => setPreference(option.value)}
                        className={`rounded-[var(--jy-radius-pill)] px-4 py-1.5 text-xs font-medium transition-colors cursor-pointer ${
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
              </section>

              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Floating Recording Widget</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Configure position, size, waveform style, opacity, and animation intensity.
                  </p>
                </div>

                <div className="grid gap-4 sm:grid-cols-2 text-xs">
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Position</span>
                    <select
                      value={widgetPrefs.position}
                      onChange={(e) =>
                        void handleUpdateWidgetPrefs({
                          position: e.target.value as WidgetPreferences["position"],
                        })
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="bottom_center">Bottom center</option>
                      <option value="top_center">Top center</option>
                      <option value="bottom_right">Bottom right</option>
                      <option value="top_right">Top right</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Size</span>
                    <select
                      value={widgetPrefs.size}
                      onChange={(e) =>
                        void handleUpdateWidgetPrefs({
                          size: e.target.value as WidgetPreferences["size"],
                        })
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="compact">Compact</option>
                      <option value="normal">Normal</option>
                      <option value="large">Large</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Animation level</span>
                    <select
                      value={widgetPrefs.animation_level}
                      onChange={(e) =>
                        void handleUpdateWidgetPrefs({
                          animation_level: e.target.value as AnimationLevel,
                        })
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="subtle">Subtle</option>
                      <option value="normal">Normal</option>
                      <option value="expressive">Expressive</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Waveform style</span>
                    <select
                      value={widgetPrefs.waveform_style}
                      onChange={(e) =>
                        void handleUpdateWidgetPrefs({
                          waveform_style: e.target.value as "bars" | "dots",
                        })
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="bars">Bars</option>
                      <option value="dots">Dots</option>
                    </select>
                  </label>
                </div>

                <label className="block space-y-1.5 text-xs">
                  <span className="font-medium text-[var(--jy-text-secondary)]">
                    Opacity: {Math.round(widgetPrefs.transparency * 100)}%
                  </span>
                  <input
                    type="range"
                    min={0.75}
                    max={1}
                    step={0.01}
                    value={widgetPrefs.transparency}
                    onChange={(e) =>
                      void handleUpdateWidgetPrefs({ transparency: Number(e.target.value) })
                    }
                    className="w-full accent-[var(--jy-accent-dark)]"
                  />
                </label>

                <label className="inline-flex items-center gap-2 text-xs font-medium cursor-pointer">
                  <input
                    type="checkbox"
                    checked={widgetPrefs.reduced_motion}
                    onChange={(e) =>
                      void handleUpdateWidgetPrefs({ reduced_motion: e.target.checked })
                    }
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                  <span>Reduce motion</span>
                </label>
              </section>
            </div>
          )}

          {section === "about" && (
            <div className="space-y-5">
            <section className="jy-card p-5 space-y-3 text-xs">
              <div className="flex items-center justify-between">
                <JusYapLogo inverted={resolvedTheme === "dark"} />
                <span className="font-code text-[var(--jy-text-muted)]">
                  v{appInfo?.version ?? "0.1.0"}
                </span>
              </div>
              <dl className="divide-y divide-[var(--jy-border-subtle)]">
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">Runtime</dt>
                  <dd className="font-code">
                    {inTauri ? `${appInfo?.platform ?? "desktop"} / ${appInfo?.arch ?? "native"}` : "browser preview"}
                  </dd>
                </div>
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">License</dt>
                  <dd>Apache License 2.0</dd>
                </div>
                <div className="flex justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">Audio Retention</dt>
                  <dd>In-memory only (never saved)</dd>
                </div>
                <div className="flex items-center justify-between py-2">
                  <dt className="text-[var(--jy-text-secondary)]">Release Channel</dt>
                  <dd>
                    <select
                      aria-label="Release channel"
                      value={releaseChannel}
                      onChange={(e) => setReleaseChannel(e.target.value as "stable" | "beta")}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-2.5 py-1 text-xs"
                    >
                      <option value="stable">Stable</option>
                      <option value="beta">Beta (opt-in)</option>
                    </select>
                  </dd>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-3 py-2">
                  <div className="space-y-0.5">
                    <dt className="text-[var(--jy-text-secondary)]">Updates</dt>
                    <dd className="text-[11px] text-[var(--jy-text-muted)]">
                      Signed updates · Confirmation required
                    </dd>
                  </div>
                  <div className="flex items-center gap-2">
                    {availableUpdate?.available ? (
                      <button
                        type="button"
                        disabled={updateInstalling}
                        onClick={() => void handleInstallUpdate()}
                        className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3 py-1.5 text-xs font-medium hover:opacity-90 disabled:opacity-50 cursor-pointer"
                      >
                        {updateInstalling
                          ? `Updating ${updateProgress?.percent ?? 0}%`
                          : `Install v${availableUpdate.version}`}
                      </button>
                    ) : null}
                    <button
                      type="button"
                      disabled={updateChecking || updateInstalling}
                      onClick={() => void handleCheckUpdates()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 disabled:opacity-50 cursor-pointer"
                    >
                      {updateChecking ? "Checking…" : "Check for Updates"}
                    </button>
                  </div>
                </div>
              </dl>
              {updateMessage ? (
                <p className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border-subtle)] bg-[var(--jy-bg)] px-3 py-2 text-xs text-[var(--jy-text-secondary)]">
                  {updateMessage}
                </p>
              ) : null}
              {updateError ? (
                <p
                  role="alert"
                  className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/35 bg-[var(--jy-status-error)]/10 px-3 py-2 text-xs text-[var(--jy-status-error)]"
                >
                  {updateError}
                </p>
              ) : null}
            </section>

            {inTauri ? (
              <details className="jy-card p-5 text-xs">
                <summary className="font-semibold text-[var(--jy-text-secondary)] cursor-pointer select-none">
                  Troubleshooting &amp; Diagnostics
                </summary>
                <div className="space-y-3 pt-4">
                  <dl className="grid grid-cols-3 gap-3 text-xs">
                    <div className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] p-3 border border-[var(--jy-border-subtle)]">
                      <dt className="text-[var(--jy-text-muted)]">Launch mode</dt>
                      <dd className="font-code mt-0.5">{engineStatus?.launch_mode ?? "—"}</dd>
                    </div>
                    <div className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] p-3 border border-[var(--jy-border-subtle)]">
                      <dt className="text-[var(--jy-text-muted)]">Uptime</dt>
                      <dd className="font-code mt-0.5">
                        {health ? `${Math.round(health.uptime_ms / 1000)}s` : "—"}
                      </dd>
                    </div>
                    <div className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-bg)] p-3 border border-[var(--jy-border-subtle)]">
                      <dt className="text-[var(--jy-text-muted)]">IPC Protocol</dt>
                      <dd className="font-code mt-0.5">
                        v{appInfo?.ipc_protocol_version ?? IPC_PROTOCOL_VERSION}
                      </dd>
                    </div>
                  </dl>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleRefreshHealth()}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-surface-elevated)] px-3.5 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 disabled:opacity-50 cursor-pointer"
                    >
                      Refresh Health
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleRestartEngine()}
                      className="rounded-[var(--jy-radius-sm)] bg-[var(--jy-text-primary)] text-[var(--jy-surface)] px-3.5 py-1.5 text-xs font-medium hover:opacity-90 disabled:opacity-50 cursor-pointer"
                    >
                      Restart Engine
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        void desktopApi.openLogsFolder().catch((err) => {
                          setUpdateError(err instanceof Error ? err.message : String(err));
                        });
                      }}
                      className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3.5 py-1.5 text-xs font-medium hover:bg-[var(--jy-secondary)]/55 cursor-pointer"
                    >
                      Open Logs Folder
                    </button>
                  </div>
                  <p className="text-[11px] text-[var(--jy-text-muted)]">
                    Local log file only (<code className="font-code">jusyap.log</code>) — no API keys, audio, or transcripts are recorded.
                  </p>
                </div>
              </details>
            ) : null}
            </div>
          )}

          {section === "privacy" && (
            <div className="space-y-5">
              <section className="jy-card p-5 space-y-4">
                <div>
                  <h2 className="text-sm font-semibold">Local Transcription History</h2>
                  <p className="text-xs text-[var(--jy-text-secondary)]">
                    Full history is disabled by default. Stored locally in SQLite only — audio and
                    API keys are never saved. Your last 10 transcripts are available separately in
                    the <strong>Recent</strong> tab. Relevant enabled{" "}
                    <strong>Personal Dictionary</strong> entries may be sent when using cloud
                    transcription or AI enhancement.
                  </p>
                </div>

                <div className="grid gap-4 sm:grid-cols-2 text-xs">
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">History mode</span>
                    <select
                      value={historyMode}
                      onChange={(e) =>
                        void handleSavePrivacy(
                          e.target.value as HistoryMode,
                          retentionDays,
                          analyticsOptIn,
                          diagnosticLogging,
                        )
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value="off">Off (recommended default)</option>
                      <option value="basic">Basic (final text + timestamp)</option>
                      <option value="advanced">Advanced (original + enhanced + metadata)</option>
                    </select>
                  </label>
                  <label className="block space-y-1.5">
                    <span className="font-medium text-[var(--jy-text-secondary)]">Retention period</span>
                    <select
                      value={retentionDays}
                      onChange={(e) =>
                        void handleSavePrivacy(
                          historyMode,
                          Number(e.target.value),
                          analyticsOptIn,
                          diagnosticLogging,
                        )
                      }
                      className="w-full rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-2 text-xs"
                    >
                      <option value={7}>7 days</option>
                      <option value={30}>30 days</option>
                      <option value={90}>90 days</option>
                      <option value={365}>365 days</option>
                    </select>
                  </label>
                </div>

                {historyMode !== "off" && inTauri ? (
                  <div className="space-y-2.5 pt-2 border-t border-[var(--jy-border-subtle)] text-xs">
                    <div className="flex gap-2">
                      <input
                        type="search"
                        placeholder="Search history…"
                        value={historySearch}
                        onChange={(e) => setHistorySearch(e.target.value)}
                        className="flex-1 rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] bg-[var(--jy-bg)] px-3 py-1.5 text-xs"
                      />
                      <button
                        type="button"
                        onClick={() => void handleRefreshHistory(historySearch)}
                        className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-border)] px-3 py-1.5 text-xs font-medium cursor-pointer"
                      >
                        Search
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          void desktopApi.clearHistory().then(() => setHistoryEntries([]));
                        }}
                        className="rounded-[var(--jy-radius-sm)] border border-[var(--jy-status-error)]/40 px-3 py-1.5 text-xs text-[var(--jy-status-error)] cursor-pointer"
                      >
                        Clear All
                      </button>
                    </div>
                    {historyEntries.length > 0 ? (
                      <ul className="divide-y divide-[var(--jy-border-subtle)]">
                        {historyEntries.map((entry) => (
                          <li key={entry.id} className="py-2 flex items-start justify-between gap-3">
                            <p className="text-xs text-[var(--jy-text-primary)]">{entry.final_text}</p>
                            <div className="flex gap-2 shrink-0">
                              <button
                                type="button"
                                onClick={() => void navigator.clipboard?.writeText(entry.final_text)}
                                className="text-[11px] text-[var(--jy-text-secondary)] hover:underline cursor-pointer"
                              >
                                Copy
                              </button>
                              <button
                                type="button"
                                onClick={() =>
                                  void desktopApi
                                    .deleteHistoryEntry(entry.id)
                                    .then(() => handleRefreshHistory(historySearch))
                                }
                                className="text-[11px] text-[var(--jy-status-error)] hover:underline cursor-pointer"
                              >
                                Delete
                              </button>
                            </div>
                          </li>
                        ))}
                      </ul>
                    ) : (
                      <p className="text-[11px] text-[var(--jy-text-muted)]">No history entries yet.</p>
                    )}
                  </div>
                ) : null}
              </section>

              <section className="jy-card p-5 space-y-3 text-xs">
                <div className="flex items-center justify-between gap-4">
                  <div>
                    <h2 className="text-sm font-semibold">Opt-in Analytics</h2>
                    <p className="text-[var(--jy-text-secondary)]">
                      Off by default. Never collects audio, transcripts, or API keys.
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    aria-label="Opt-in analytics"
                    checked={analyticsOptIn}
                    onChange={(e) =>
                      void handleSavePrivacy(
                        historyMode,
                        retentionDays,
                        e.target.checked,
                        diagnosticLogging,
                      )
                    }
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                </div>
                <div className="flex items-center justify-between gap-4 pt-3 border-t border-[var(--jy-border-subtle)]">
                  <div>
                    <h2 className="text-sm font-semibold">Local Diagnostic Logs</h2>
                    <p className="text-[var(--jy-text-secondary)]">
                      Written locally to stderr only — scrubbed of secrets, audio, and transcripts.
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    aria-label="Local diagnostic logs"
                    checked={diagnosticLogging}
                    onChange={(e) =>
                      void handleSavePrivacy(
                        historyMode,
                        retentionDays,
                        analyticsOptIn,
                        e.target.checked,
                      )
                    }
                    className="h-4 w-4 accent-[var(--jy-accent-dark)]"
                  />
                </div>
              </section>
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
