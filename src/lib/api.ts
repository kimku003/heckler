import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Settings, Status } from "./types";

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export function updateSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>("update_settings", { settings });
}

export function getStatus(): Promise<Status> {
  return invoke<Status>("get_status");
}

export function sendTestNotification(): Promise<void> {
  return invoke<void>("send_test_notification");
}

export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_autostart", { enabled });
}

export function onSettingsChanged(
  handler: (settings: Settings) => void,
): Promise<UnlistenFn> {
  return listen<Settings>("settings-changed", (event) => {
    handler(event.payload);
  });
}

export function onStatusChanged(
  handler: (status: Status) => void,
): Promise<UnlistenFn> {
  return listen<Status>("status-changed", (event) => {
    handler(event.payload);
  });
}
