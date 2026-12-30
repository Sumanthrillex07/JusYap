/**
 * Typed bridge to Tauri 2 commands & events.
 *
 * Detects whether the frontend is running inside the real Tauri desktop shell
 * or a plain browser. Never fabricates engine health, audio levels, or IPC
 * responses when running outside Tauri.
 */

import type { AnimationLevel, RecordingMode, WritingMode } from "@shared/contracts/ipc";

export type WidgetPosition = "bottom_center" | "top_center" | "bottom_right" | "top_right";
export type WidgetSize = "compact" | "normal" | "large";

export interface AppModeMapping {
  pattern: string;
  mode: WritingMode;
}

export interface DetectedAppContext {
  app_name: string;
  app_id: string;
  window_title?: string;
  is_browser: boolean;
}

export type HistoryMode = "off" | "basic" | "advanced";

export interface HistoryEntry {
  id: number;
  original_text: string | null;
  final_text: string;
  writing_mode: string | null;
  app_name: string | null;
  provider_id: string | null;
  created_at_ms: number;
}

export interface RecentTranscript {
  id: number;
  final_text: string;
  writing_mode: string | null;
  app_name: string | null;
  created_at_ms: number;
}

export interface DictionaryEntry {
  id: number;
  preferred_term: string;
  spoken_variations: string[];
  category: string | null;
  notes: string | null;
  enabled: boolean;
  created_at_ms: number;
  updated_at_ms: number;
}

export interface DictionaryEntryInput {
  preferred_term: string;
  spoken_variations: string[];
  category: string | null;
  notes: string | null;
  enabled: boolean;
}

export interface DictionaryImportResult {
  imported: number;
  skipped: number;
  errors: string[];
}

export type TransformPhase =
  | "idle"
  | "capturing_selection"
  | "selection_captured"
  | "recording_instruction"
  | "transcribing_instruction"
  | "processing_transformation"
  | "preview_ready"
  | "replacing_selection"
  | "success"
  | "error"
  | "cancelled";

export interface TransformSession {
  phase: TransformPhase;
  operation_id: string | null;
  target_hwnd: number | null;
  target_app_name: string | null;
  selected_text: string;
  instruction: string;
  transformed_text: string;
  message: string | null;
  error: string | null;
  can_replace: boolean;
  is_deletion?: boolean;
}

export interface WidgetPreferences {
  position: WidgetPosition;
  size: WidgetSize;
  transparency: number;
  animation_level: AnimationLevel;
  reduced_motion: boolean;
  waveform_style: "bars" | "dots";
}

export interface AppInfo {
  name: string;
  version: string;
  ipc_protocol_version: string;
  platform: string;
  arch: string;
}

export interface UpdateInfo {
  available: boolean;
  current_version: string;
  version: string | null;
  body: string | null;
  date: string | null;
  channel: string;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
  percent: number;
}

export type EngineLifecycleState =
  | "stopped"
  | "starting"
  | "ready"
  | "crashed"
  | "shutting_down";

export type InsertionBehavior =
  | "auto_insert"
  | "preview_before_insert"
  | "clipboard_only";

export interface ShortcutConfig {
  accelerator: string;
  recording_mode: RecordingMode;
}

export interface AudioDeviceInfo {
  device_id: string;
  name: string;
  channels: number;
  sample_rate_hz: number;
  is_default: boolean;
}

export interface SupervisorStatus {
  state: EngineLifecycleState;
  launch_mode: string;
  last_error: string | null;
}

export interface ModelStatusInfo {
  model_id: string;
  provider_id: string;
  display_name: string;
  description: string;
  size_bytes: number;
  min_ram_gb: number;
  license_id: string;
  installed: boolean;
  recommended: boolean;
  compatible: boolean;
}

export interface TranscriptionProviderMeta {
  provider_id: string;
  display_name: string;
  kind: "local" | "cloud";
  supports_live_streaming: boolean;
  requires_api_key: boolean;
  license_note: string;
  privacy_note: string;
  available: boolean;
}

export interface ModelListResult {
  models_dir: string;
  system_ram_gb: number;
  free_disk_bytes: number;
  recommended_model_id: string;
  models: ModelStatusInfo[];
  providers: TranscriptionProviderMeta[];
}

export interface TinyAsrPackStatus {
  pack_id: string;
  display_name: string;
  description: string;
  size_bytes: number;
  disk_bytes: number | null;
  languages: string[];
  recommended: boolean;
  license: string;
  installed: boolean;
}

export interface TinyAsrStatus {
  models_dir: string;
  vad_installed: boolean;
  lid_installed: boolean;
  active_pack_id: string | null;
  packs: TinyAsrPackStatus[];
}

export interface TinyAsrDownloadProgress {
  pack_id: string;
  downloaded_bytes: number;
  total_bytes: number;
  percent: number;
  status: string;
  error?: string;
}

export interface SettingsSnapshot {
  default_writing_mode: WritingMode;
  minimize_to_tray: boolean;
  insertion_behavior: InsertionBehavior;
  selected_device_id: string | null;
  spoken_language: string;
  output_language: string;
  transcription_provider: string;
  enhancement_enabled: boolean;
  primary_enhancement_provider: string;
  fallback_enhancement_provider: string | null;
  shortcut: ShortcutConfig;
  paste_last_shortcut: string;
  transform_shortcut: string;
  widget: WidgetPreferences;
  app_mappings: AppModeMapping[];
  history_mode: HistoryMode;
  history_retention_days: number;
  analytics_opt_in: boolean;
  diagnostic_logging: boolean;
  active_operation_id: string | null;
  engine: SupervisorStatus;
}

export interface EngineHealth {
  status: string;
  engine_version: string;
  protocol_version: string;
  uptime_ms: number;
  active_operation_id: string | null;
  loaded_model_id?: string | null;
  audio_backend?: string;
}

type TauriInternals = {
  invoke: <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
};

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.__TAURI_INTERNALS__?.invoke === "function"
  );
}

async function invokeCommand<T>(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (!isTauriRuntime() || !window.__TAURI_INTERNALS__) {
    throw new Error("Tauri desktop runtime is not available in browser preview.");
  }
  return window.__TAURI_INTERNALS__.invoke<T>(cmd, args);
}

export const desktopApi = {
  getAppInfo: () => invokeCommand<AppInfo>("get_app_info"),
  getSettingsSnapshot: () => invokeCommand<SettingsSnapshot>("get_settings_snapshot"),
  getEngineHealth: () => invokeCommand<EngineHealth>("get_engine_health"),
  restartEngine: () => invokeCommand<SettingsSnapshot>("restart_engine"),
  listAudioDevices: () =>
    invokeCommand<{ devices: AudioDeviceInfo[] }>("list_audio_devices"),
  setSelectedDevice: (deviceId: string | null, deviceName?: string | null) =>
    invokeCommand<string | null>("set_selected_device", {
      deviceId,
      deviceName: deviceName ?? null,
    }),
  startRecording: () => invokeCommand<string>("start_recording"),
  stopRecording: () => invokeCommand<string>("stop_recording"),
  cancelOperation: (operationId: string) =>
    invokeCommand<Record<string, unknown>>("cancel_operation", { operationId }),
  setShortcutConfig: (config: ShortcutConfig) =>
    invokeCommand<ShortcutConfig>("set_shortcut_config", { config }),
  setPasteLastShortcut: (accelerator: string) =>
    invokeCommand<string>("set_paste_last_shortcut", { accelerator }),
  setTransformShortcut: (accelerator: string) =>
    invokeCommand<string>("set_transform_shortcut", { accelerator }),
  transformGetState: () =>
    invokeCommand<TransformSession>("transform_get_state"),
  transformSetSelectedText: (text: string) =>
    invokeCommand<TransformSession>("transform_set_selected_text", { text }),
  transformStartRecording: () =>
    invokeCommand<string>("transform_start_recording"),
  transformStopRecording: () => invokeCommand<void>("transform_stop_recording"),
  transformSubmitInstruction: (instruction: string) =>
    invokeCommand<string>("transform_submit_instruction", { instruction }),
  transformReplace: () => invokeCommand<string>("transform_replace"),
  transformCancel: () => invokeCommand<void>("transform_cancel"),
  pasteLastTranscript: () => invokeCommand<string>("paste_last_transcript"),
  listRecentTranscripts: () =>
    invokeCommand<RecentTranscript[]>("list_recent_transcripts"),
  deleteRecentTranscript: (id: number) =>
    invokeCommand<boolean>("delete_recent_transcript", { id }),
  clearRecentTranscripts: () => invokeCommand<void>("clear_recent_transcripts"),
  copyRecentTranscript: (text: string) =>
    invokeCommand<void>("copy_recent_transcript", { text }),
  pasteRecentTranscript: (text: string) =>
    invokeCommand<string>("paste_recent_transcript", { text }),
  listDictionaryEntries: (search?: string, category?: string) =>
    invokeCommand<DictionaryEntry[]>("list_dictionary_entries", {
      search: search ?? null,
      category: category ?? null,
    }),
  addDictionaryEntry: (entry: DictionaryEntryInput) =>
    invokeCommand<DictionaryEntry>("add_dictionary_entry", { entry }),
  updateDictionaryEntry: (id: number, entry: DictionaryEntryInput) =>
    invokeCommand<DictionaryEntry>("update_dictionary_entry", { id, entry }),
  setDictionaryEntryEnabled: (id: number, enabled: boolean) =>
    invokeCommand<boolean>("set_dictionary_entry_enabled", { id, enabled }),
  deleteDictionaryEntry: (id: number) =>
    invokeCommand<boolean>("delete_dictionary_entry", { id }),
  importDictionaryEntries: (entries: DictionaryEntryInput[]) =>
    invokeCommand<DictionaryImportResult>("import_dictionary_entries", { entries }),
  exportDictionaryEntries: () =>
    invokeCommand<string>("export_dictionary_entries"),
  openLogsFolder: () => invokeCommand<string>("open_logs_folder"),
  checkForUpdates: (channel: "stable" | "beta" = "stable") =>
    invokeCommand<UpdateInfo>("check_for_updates", { channel }),
  installUpdate: (channel: "stable" | "beta" = "stable") =>
    invokeCommand<void>("install_update", { channel }),
  setInsertionBehavior: (behavior: InsertionBehavior) =>
    invokeCommand<InsertionBehavior>("set_insertion_behavior", { behavior }),
  setDefaultWritingMode: (mode: WritingMode) =>
    invokeCommand<WritingMode>("set_default_writing_mode", { mode }),
  setMinimizeToTray: (enabled: boolean) =>
    invokeCommand<boolean>("set_minimize_to_tray", { enabled }),
  setTranscriptionPreferences: (
    providerId: string,
    spokenLanguage: string,
    outputLanguage: string,
  ) =>
    invokeCommand<void>("set_transcription_preferences", {
      providerId,
      spokenLanguage,
      outputLanguage,
    }),
  listModels: (modelsDir?: string) =>
    invokeCommand<ModelListResult>("list_models", { modelsDir: modelsDir ?? null }),
  tinyasrStatus: () => invokeCommand<TinyAsrStatus>("tinyasr_status"),
  tinyasrDownloadPack: (packId: string, userConsent: boolean) =>
    invokeCommand<void>("tinyasr_download_pack", { packId, userConsent }),
  tinyasrCancelDownload: (packId: string) =>
    invokeCommand<boolean>("tinyasr_cancel_download", { packId }),
  tinyasrDeletePack: (packId: string) =>
    invokeCommand<boolean>("tinyasr_delete_pack", { packId }),
  tinyasrUnload: () => invokeCommand<void>("tinyasr_unload"),
  downloadModel: (modelId: string, userConsent: boolean) =>
    invokeCommand<Record<string, unknown>>("download_model", { modelId, userConsent }),
  cancelModelDownload: (modelId: string) =>
    invokeCommand<Record<string, unknown>>("cancel_model_download", { modelId }),
  deleteModel: (modelId: string) =>
    invokeCommand<Record<string, unknown>>("delete_model", { modelId }),
  loadModel: (modelId: string) =>
    invokeCommand<Record<string, unknown>>("load_model", { modelId }),
  testTranscriptionProvider: (providerId: string) =>
    invokeCommand<{ ok: boolean; message: string }>("test_transcription_provider", {
      providerId,
    }),
  setProviderApiKey: (providerId: string, apiKey: string) =>
    invokeCommand<boolean>("set_provider_api_key", { providerId, apiKey }),
  hasProviderApiKey: (providerId: string) =>
    invokeCommand<boolean>("has_provider_api_key", { providerId }),
  deleteProviderApiKey: (providerId: string) =>
    invokeCommand<boolean>("delete_provider_api_key", { providerId }),
  setEnhancementPreferences: (
    enabled: boolean,
    primaryProvider: string,
    fallbackProvider: string | null,
  ) =>
    invokeCommand<void>("set_enhancement_preferences", {
      enabled,
      primaryProvider,
      fallbackProvider,
    }),
  setWidgetPreferences: (prefs: WidgetPreferences) =>
    invokeCommand<WidgetPreferences>("set_widget_preferences", { prefs }),
  getWidgetInitState: () =>
    invokeCommand<{ writing_mode: WritingMode; prefs: WidgetPreferences }>(
      "get_widget_init_state",
    ),
  showWidget: () => invokeCommand<void>("show_widget"),
  hideWidget: () => invokeCommand<void>("hide_widget"),
  setWidgetExpanded: (expanded: boolean) =>
    invokeCommand<void>("set_widget_expanded", { expanded }),
  getActiveAppContext: () => invokeCommand<DetectedAppContext>("get_active_app_context"),
  setAppMappings: (mappings: AppModeMapping[]) =>
    invokeCommand<AppModeMapping[]>("set_app_mappings", { mappings }),
  setPrivacyPreferences: (
    historyMode: HistoryMode,
    retentionDays: number,
    analyticsOptIn: boolean,
    diagnosticLogging: boolean,
  ) =>
    invokeCommand<void>("set_privacy_preferences", {
      historyMode,
      retentionDays,
      analyticsOptIn,
      diagnosticLogging,
    }),
  listHistory: (search?: string, appFilter?: string) =>
    invokeCommand<HistoryEntry[]>("list_history", {
      search: search ?? null,
      appFilter: appFilter ?? null,
    }),
  deleteHistoryEntry: (id: number) =>
    invokeCommand<boolean>("delete_history_entry", { id }),
  clearHistory: () => invokeCommand<void>("clear_history"),
};
