import { get, writable } from "svelte/store";
import { displayLanguage } from "$lib/i18n";
import { localizeUi } from "$lib/i18n/ui";
import { project, type GitBackupStatus, type GitDestination } from "$lib/project/client";
import { friendly } from "./snapshot-helpers";

type BackupView = {
  root: string;
  status: GitBackupStatus | null;
  running: boolean;
  error: string;
};
const empty = { root: "", status: null, running: false, error: "" };
export const backupView = writable<BackupView>(empty);

let monitored = "";
let generation = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let request = "";

// Only the application shell owns the timer. Closing the Snapshots panel
// does not cancel an upload. Rust rechecks consent and the due time.
function publish(root: string, status: GitBackupStatus) {
  clearTimeout(timer);
  backupView.set({ root, status, running: !!request, error: "" });
  const due = status.automatic?.retryAt;
  if (root !== monitored || request || due == null || !status.automatic?.pending.length) return;
  timer = setTimeout(() => void runPending(root), Math.max(0, Math.min(900_000, due - Date.now())));
}

async function runPending(root: string) {
  if (!root || monitored !== root || request) return;
  const id = crypto.randomUUID();
  request = id;
  const token = ++generation;
  backupView.update((view) => ({ ...view, running: true }));
  try {
    const result = await project.gitRunPendingBackup(root, id);
    if (request !== id) return;
    request = "";
    if (token === generation) publish(root, result);
    else await refreshBackup(root);
  } catch (cause) {
    if (request !== id) return;
    request = "";
    backupView.update((view) => ({ ...view, running: false, error: friendly(cause) }));
    // A manual transfer may own the remote. Check local state again
    // instead of starting an upload with outdated permission.
    timer = setTimeout(() => void refreshBackup(root), 15_000);
  }
}

function cancelPending() {
  clearTimeout(timer);
  ++generation;
  if (request) void project.gitCancelSnapshot(request).catch(() => {});
  request = "";
}

export function monitorBackup(root: string) {
  monitored = root;
  backupView.set({ ...empty, root });
  if (root) void refreshBackup(root);
  return () => {
    monitored = "";
    cancelPending();
    backupView.set(empty);
  };
}

export async function refreshBackup(root: string) {
  if (!root || root !== monitored) return;
  const token = ++generation;
  try {
    const status = await project.gitBackupStatus(root);
    if (token === generation) publish(root, status);
  } catch (cause) {
    if (token === generation) {
      clearTimeout(timer);
      backupView.update((view) => ({ ...view, error: friendly(cause) }));
    }
  }
}

export async function setAutomaticBackup(root: string, target: GitDestination | null) {
  if (root !== monitored) throw new Error("The active project changed.");
  const status = await project.gitSetAutomaticBackup(root, target);
  if (root !== monitored) return;
  cancelPending();
  publish(root, status);
}

export function backupSummary(view: BackupView, head?: string | null) {
  const language = get(displayLanguage);
  const grant = view.status?.automatic;
  const receipt = view.status?.receipts
    .filter(
      (item) =>
        !grant ||
        (item.remote.name === grant.target.remote.name &&
          item.remote.pushUrl === grant.target.remote.pushUrl &&
          item.branch === grant.target.branch),
    )
    .at(-1);
  const pending = grant?.pending.length ?? 0;
  const retry =
    grant?.error && grant.retryAt
      ? localizeUi("Next retry at {0}.", new Date(grant.retryAt).toLocaleTimeString(language))
      : "";
  const problem = view.error || grant?.error || view.status?.notice;
  const label = view.running
    ? localizeUi("Backing up snapshots")
    : problem && !retry
      ? localizeUi("Backup needs attention")
      : pending
        ? localizeUi("Backup pending")
        : receipt
          ? localizeUi("Last confirmed backup")
          : grant
            ? localizeUi("Automatic backup on")
            : localizeUi("Automatic backup off");
  const detail = [
    pending
      ? localizeUi(
          pending === 1 ? "{0} snapshot pending for {1}." : "{0} snapshots pending for {1}.",
          pending,
          grant?.target.remote.name ?? "",
        )
      : "",
    problem,
    retry,
    receipt && head && receipt.hash !== head ? localizeUi("The latest snapshot is different.") : "",
    receipt && problem ? localizeUi("Current remote state unconfirmed.") : "",
    receipt
      ? localizeUi(
          "{0} · {1} · {2} confirmed {3}.",
          receipt.remote.name,
          receipt.branch,
          receipt.hash.slice(0, 10),
          new Date(receipt.confirmedAt).toLocaleString(language),
        )
      : localizeUi("No backup confirmed on this device."),
  ]
    .filter(Boolean)
    .join(" ");
  return {
    label,
    detail,
    needsAttention: Boolean(problem),
    tone: view.running ? ("busy" as const) : problem || pending ? ("warning" as const) : ("neutral" as const),
  };
}
