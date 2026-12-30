import { Channel, invoke } from "@tauri-apps/api/core";
import { en } from "./i18n/en.ts";
import type { UpdateChannelPreference } from "./project/types";

export type { UpdateChannelPreference };

export const DOWNLOAD_PAGE = "https://github.com/daena-archive/daena/releases";
export const UPDATE_CHANNEL_STORAGE_KEY = "daena-update-channel";

export type AppUpdateCheck = {
  current: string;
  latest: string;
  newer: boolean;
  htmlUrl: string;
  releaseChannel: "stable" | "beta" | "alpha";
  latestPrerelease: boolean;
  updateChannelPreference: UpdateChannelPreference;
  download?: { kind: "available"; id: string } | { kind: "unsupported" | "missing" };
};

export type DownloadProgress = { received: number; total: number | null; verifying: boolean };

export function downloadUpdate(id: string, onProgress: (event: DownloadProgress) => void) {
  return invoke<string>("app_download_update", { id, progress: new Channel<DownloadProgress>(onProgress) });
}

export function cancelUpdate(id: string, retry = false) {
  return invoke<string | null>("app_cancel_update", { id, retry });
}

export const updateInstall = {
  prepare: (id: string) => invoke<string>("app_prepare_update", { id }),
  cancel: (ticket: string) => invoke<void>("app_cancel_install", { ticket }),
  start: (ticket: string, projectRoot: string | null) => invoke<void>("app_install_update", { ticket, projectRoot }),
  outcome: () => invoke<{ installed: boolean; expected: string | null } | null>("app_update_outcome"),
};

export function normalizeUpdateChannelPreference(value: unknown): UpdateChannelPreference {
  return value === "stable" || value === "beta" || value === "alpha" || value === "auto" ? value : "auto";
}

export function readUpdateChannelPreference(storage?: Pick<Storage, "getItem">): UpdateChannelPreference {
  try {
    return normalizeUpdateChannelPreference((storage ?? localStorage).getItem(UPDATE_CHANNEL_STORAGE_KEY));
  } catch {
    return "auto";
  }
}

export function cacheUpdateChannelPreference(
  preference: UpdateChannelPreference,
  storage?: Pick<Storage, "setItem">,
): void {
  try {
    (storage ?? localStorage).setItem(UPDATE_CHANNEL_STORAGE_KEY, preference);
  } catch {
    // Preference still applies for this session when storage is unavailable.
  }
}

export function formatUpdateMessage(
  result: AppUpdateCheck,
  copy: Pick<
    typeof en.settings,
    "updateAvailable" | "upToDate" | "beta" | "alpha" | "stable" | "preview"
  > = en.settings,
): string {
  if (result.newer) {
    const preview = result.latestPrerelease && !result.latest.split("+")[0].includes("-");
    return copy.updateAvailable(result.latest, preview ? copy.preview : null);
  }
  return copy.upToDate(result.current, result.releaseChannel === "stable" ? null : copy[result.releaseChannel]);
}

export async function openDownloadPage(url = DOWNLOAD_PAGE): Promise<void> {
  await invoke("open_external_url", { url });
}

export async function checkAppUpdate(
  channelPreference: UpdateChannelPreference = readUpdateChannelPreference(),
): Promise<AppUpdateCheck> {
  return invoke<AppUpdateCheck>("app_check_update", { channelPreference });
}
