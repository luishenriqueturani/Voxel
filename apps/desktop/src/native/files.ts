import { isTauri } from "@tauri-apps/api/core";
import { openPath, openUrl } from "@tauri-apps/plugin-opener";

export async function openLocalPath(path: string): Promise<void> {
  if (!isTauri()) {
    return;
  }
  await openPath(path);
}

export async function openWebUrl(url: string): Promise<void> {
  if (!isTauri()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}
