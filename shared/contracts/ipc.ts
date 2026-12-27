/**
 * JusYap Shared IPC Contracts (Protocol v1.0.0)
 *
 * Mirrors shared/schemas/ipc-envelope.schema.json and ipc-messages.schema.json.
 * Keep Rust, Python, and TypeScript definitions synchronized.
 */

export const IPC_PROTOCOL_VERSION = "1.0.0" as const;

export type WritingMode =
  | "standard"
  | "smart"
  | "professional"
  | "developer"
  | "casual";

export type RecordingMode = "toggle" | "hold";

export type WidgetState =
  | "hidden"
  | "appearing"
  | "recording"
  | "recording_live"
  | "processing"
  | "enhancing"
  | "inserting"
  | "success"
  | "error"
  | "cancelled";

export type AnimationLevel = "subtle" | "normal" | "expressive";

export type ThemePreference = "light" | "dark" | "system";

export type TranscriptionProviderKind = "local" | "cloud";

export type LocalTranscriptionProviderId = "whisper_cpp" | "faster_whisper";

export type CloudTranscriptionProviderId = "openai_whisper" | "groq_whisper";

export type EnhancementProviderId =
  | "groq"
  | "openai"
  | "gemini"
  | "anthropic"
  | "ollama"
  | "openai_compatible";

/** Exact UI display order specified in product requirements. */
export const ENHANCEMENT_PROVIDER_ORDER: readonly EnhancementProviderId[] = [
  "groq",
  "openai",
  "gemini",
  "anthropic",
  "ollama",
  "openai_compatible",
] as const;

export interface ApplicationContext {
  app_name: string;
  app_id: string;
  window_title?: string;
  is_browser?: boolean;
}

export const DEFAULT_APP_WRITING_MODES: ReadonlyArray<{
  appName: string;
  mode: WritingMode;
}> = [
  { appName: "WhatsApp", mode: "casual" },
  { appName: "Gmail", mode: "professional" },
  { appName: "VS Code", mode: "developer" },
  { appName: "Slack", mode: "casual" },
  { appName: "Notion", mode: "smart" },
  { appName: "Notepad", mode: "standard" },
] as const;

export type IpcErrorCode =
  | "PROTOCOL_ERROR"
  | "VERSION_MISMATCH"
  | "INVALID_PARAMS"
  | "UNKNOWN_METHOD"
  | "NOT_INITIALIZED"
  | "BUSY"
  | "TIMEOUT"
  | "CANCELLED"
  | "AUDIO_DEVICE_ERROR"
  | "AUDIO_DEVICE_DISCONNECTED"
  | "RECORDING_LIMIT_REACHED"
  | "MODEL_NOT_INSTALLED"
  | "MODEL_LOAD_FAILED"
  | "MODEL_DOWNLOAD_FAILED"
  | "TRANSCRIPTION_FAILED"
  | "ENHANCEMENT_FAILED"
  | "PROVIDER_UNAVAILABLE"
  | "PROVIDER_AUTH_FAILED"
  | "NETWORK_ERROR"
  | "INSERTION_FAILED"
  | "INTERNAL_ERROR";

export interface IpcError {
  code: IpcErrorCode;
  message: string;
  recoverable: boolean;
  details?: Record<string, unknown>;
}

export type IpcRequestMethod =
  | "engine.init"
  | "engine.health"
  | "engine.shutdown"
  | "audio.list_devices"
  | "recording.start"
  | "recording.stop"
  | "operation.cancel"
  | "transcription.transcribe"
  | "enhancement.enhance"
  | "model.list"
  | "model.load"
  | "model.unload"
  | "model.download"
  | "model.download.cancel"
  | "model.delete"
  | "provider.test";

export type IpcEventName =
  | "engine.ready"
  | "recording.started"
  | "recording.stopped"
  | "recording.warning"
  | "audio.level"
  | "transcription.progress"
  | "transcription.completed"
  | "enhancement.started"
  | "enhancement.completed"
  | "insertion.request"
  | "model.download.progress"
  | "model.loaded"
  | "operation.cancelled"
  | "engine.error";

export interface IpcRequestEnvelope<P extends Record<string, unknown> = Record<string, unknown>> {
  protocol_version: typeof IPC_PROTOCOL_VERSION;
  kind: "request";
  id: string;
  method: IpcRequestMethod;
  params: P;
  timeout_ms?: number;
  timestamp_ms: number;
}

export interface IpcResponseEnvelope<R extends Record<string, unknown> = Record<string, unknown>> {
  protocol_version: typeof IPC_PROTOCOL_VERSION;
  kind: "response";
  id: string;
  ok: boolean;
  result?: R;
  error?: IpcError;
  timestamp_ms: number;
}

export interface IpcEventEnvelope<P extends Record<string, unknown> = Record<string, unknown>> {
  protocol_version: typeof IPC_PROTOCOL_VERSION;
  kind: "event";
  event: IpcEventName;
  operation_id?: string;
  payload: P;
  timestamp_ms: number;
}

export interface EngineHealthResult {
  status: "ready" | "degraded" | "busy" | "shutting_down";
  engine_version: string;
  protocol_version: typeof IPC_PROTOCOL_VERSION;
  uptime_ms: number;
  active_operation_id: string | null;
  loaded_model_id?: string | null;
  audio_backend?: string;
}

export interface AudioLevelPayload {
  operation_id: string;
  rms: number;
  peak: number;
  elapsed_ms: number;
  is_speech: boolean;
}
