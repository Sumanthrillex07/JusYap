/**
 * Typed bridge to Tauri 2 commands & events.
 *
 * Detects whether the frontend is running inside the real Tauri desktop shell
 * or a plain browser. Never fabricates engine health or IPC responses when
 * running outside Tauri.
 */

import type { WritingMode } from "@shared/contracts/ipc";

export interface AppInfo {
  name: string;
  version: string;
  ipc_protocol_version: string;
  platform: string;
  arch: string;
}

export type EngineLifecycleState =
  | "stopped"
  | "starting"
  | "ready"
  | "crashed"
  | "shutting_down";

export interface SupervisorStatus {
  state: EngineLifecycleState;
  launch_mode: string;
  last_error: string | null;
}

export interface SettingsSnapshot {
  default_writing_mode: WritingMode;
  minimize_to_tray: boolean;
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

type TauriEventGlobal = {
  listen?: <T>(
    event: string,
    handler: (ev: { payload: T }) => void,
  ) => Promise<() => void>;
};

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
    __TAURI__?: { event?: TauriEventGlobal };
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
  setDefaultWritingMode: (mode: WritingMode) =>
    invokeCommand<WritingMode>("set_default_writing_mode", { mode }),
  setMinimizeToTray: (enabled: boolean) =>
    invokeCommand<boolean>("set_minimize_to_tray", { enabled }),
};
