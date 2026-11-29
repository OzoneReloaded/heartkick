/// Typed wrappers around the Tauri command surface.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  DeviceInfo,
  EngineEvent,
  EngineSnapshot,
  HrSample,
  OverlayMode,
  OverlayPrefs,
} from "./types";

export const api = {
  snapshot: () => invoke<EngineSnapshot>("snapshot"),
  scan: (timeout_ms = 5000, filter_hr = true) =>
    invoke<DeviceInfo[]>("scan", { timeoutMs: timeout_ms, filterHr: filter_hr }),
  connect: (address: string) => invoke<void>("connect", { address }),
  disconnect: () => invoke<void>("disconnect"),
  resetSession: () => invoke<void>("reset_session"),
  history: (limit = 300) => invoke<{ samples: HrSample[] }>("history", { limit }),
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),
  configPaths: () => invoke<{ config: string; data: string }>("config_paths"),
  saveDevice: (address: string) => invoke<void>("save_device", { address }),
  getLogs: (limit = 200) => invoke<string[]>("get_logs", { limit }),
  getOverlayHtml: () => invoke<string | null>("get_overlay_html"),
  saveOverlayHtml: (html: string) => invoke<void>("save_overlay_html", { html }),
  resetOverlayHtml: () => invoke<void>("reset_overlay_html"),
  getDefaultOverlayHtml: () => invoke<string>("get_default_overlay_html"),
  // Native always-on-top mini overlay window (desktop only).
  overlayPrefs: () => invoke<OverlayPrefs>("overlay_get_prefs"),
  overlayOpen: () => invoke<void>("overlay_open"),
  overlayClose: () => invoke<void>("overlay_close"),
  overlaySetMode: (mode: OverlayMode) => invoke<void>("overlay_set_mode", { mode }),
  overlaySetPinned: (pinned: boolean) => invoke<void>("overlay_set_pinned", { pinned }),
  overlaySetClickThrough: (enabled: boolean) =>
    invoke<void>("overlay_set_click_through", { enabled }),
  overlayStartDrag: () => invoke<void>("overlay_start_drag"),
  overlayContextMenu: () => invoke<void>("overlay_context_menu"),
};

export function onEngineEvent(handler: (e: EngineEvent) => void): Promise<UnlistenFn> {
  return listen<EngineEvent>("heartkick://event", (e) => handler(e.payload));
}

export function onOverlayPrefs(handler: (p: OverlayPrefs) => void): Promise<UnlistenFn> {
  return listen<OverlayPrefs>("heartkick://overlay-prefs", (e) => handler(e.payload));
}
