import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl } from "@tauri-apps/plugin-opener";
import type {
  AppSettings,
  ConversionSummary,
  ConvertRequest,
  FileStatusEvent,
} from "../types/conversion";

export async function pickFiles(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    directory: false,
  });

  if (!selected) {
    return [];
  }

  return Array.isArray(selected) ? selected : [selected];
}

export async function pickFolder(): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
  });

  return typeof selected === "string" ? selected : null;
}

export async function loadSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

export async function saveDefaultOutputDir(path: string | null): Promise<AppSettings> {
  return invoke<AppSettings>("update_default_output_dir", { path });
}

export async function runConversion(request: ConvertRequest): Promise<ConversionSummary> {
  return invoke<ConversionSummary>("run_conversion", { request });
}

export async function listenForDragDrop(handler: (paths: string[]) => void): Promise<() => void> {
  return getCurrentWindow().onDragDropEvent((event) => {
    if (event.payload.type === "drop") {
      handler(event.payload.paths);
    }
  });
}

export async function listenForFileStatus(
  handler: (payload: FileStatusEvent) => void,
): Promise<() => void> {
  return getCurrentWindow().listen<FileStatusEvent>("conversion://file-status", (event) => {
    handler(event.payload);
  });
}

export async function listenForTaskSummary(
  handler: (payload: ConversionSummary) => void,
): Promise<() => void> {
  return getCurrentWindow().listen<ConversionSummary>("conversion://task-summary", (event) => {
    handler(event.payload);
  });
}

export async function revealOutput(path: string): Promise<void> {
  await openPath(path);
}

export async function openExternalUrl(url: string): Promise<void> {
  await openUrl(url);
}
