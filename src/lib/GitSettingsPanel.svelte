<script lang="ts">
import ProjectSectionHeading from "$lib/shell/ProjectSectionHeading.svelte";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { displayLanguage } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import {
  X,
  Sparkles,
  ChevronDown,
  ChevronRight,
  GitBranch,
  DatabaseZap,
  History,
  Cable,
  FileText,
} from "@lucide/svelte";
import { listen } from "@tauri-apps/api/event";
import { onDestroy, tick, untrack } from "svelte";
import { providerError } from "$lib/ai/remote";
import SnapshotReader from "$lib/git/SnapshotReader.svelte";
import GitConflictReview from "$lib/git/GitConflictReview.svelte";
import { formatDiffLineForDisplay } from "$lib/git/diff-display";
import {
  buildChangeGroups,
  changeStatus,
  diffLineClass,
  formatSnapshotMessage,
  friendly,
  groupSnapshotChanges,
  isDiffMetadata,
  selectedPathsFromGroups,
  snapshotChangeLabel,
  snapshotDateLabel,
  snapshotMessageBody,
  snapshotMessageTitle,
  type ChangeGroup,
} from "$lib/git/snapshot-helpers";
import { backupSummary, backupView, refreshBackup, setAutomaticBackup } from "$lib/git/backup";
import {
  project,
  type Entity,
  type GitChange,
  type GitLogEntry,
  type GitPreflight,
  type GitDestination,
  type GitDestinationState,
  type GitRemote,
  type GitStatus,
  type GitToolInfo,
  type GitUpstream,
  type AiStreamEvent,
} from "$lib/project/client";

let {
  projectOpen,
  projectId,
  aiEnabled = false,
  aiInstruction = "",
  onError,
  onBusyMessage,
  beforeWrite,
  onReviewPortable,
  onStatusChange,
}: {
  projectOpen: boolean;
  projectId: string;
  aiEnabled?: boolean;
  aiInstruction?: string;
  onError: (message: string) => void;
  onBusyMessage?: (message: string) => void;
  onReviewPortable: () => Promise<void>;
  beforeWrite?: () => Promise<boolean>;
  onStatusChange?: (status: GitStatus | null) => void;
} = $props();

type RemoteModalMode = "add" | "edit";

let tool = $state<GitToolInfo | null>(null);
let status = $state<GitStatus | null>(null);
let preflight = $state<GitPreflight | null>(null);
let remotes = $state<GitRemote[]>([]);
let entities = $state<Entity[]>([]);
let log = $state<GitLogEntry[]>([]);
let historyQuery = $state("");
let hasOlder = $state(false);
let loadingOlder = $state(false);
let reader = $state<GitLogEntry | null>(null);
let unavailable = $state<string[]>([]);
type Inspection = { issues: string[]; failed: boolean };
let inspected = $state<Record<string, Inspection>>({});
let inspecting = $state("");
let subset = $state<Inspection | null>(null);
let pushInspection = $state<Inspection | null>(null);
let acceptIncomplete = $state(false);
let returnFocus: HTMLElement | null = null;
let previewPath = $state("");
let previewText = $state("");
let previewToken = 0;
let snapshotResult = $state("");
let signingFailed = $state(false);
let visibleLog = $derived.by(() => {
  const term = historyQuery.trim().toLocaleLowerCase();
  return term
    ? log.filter((entry) =>
        [entry.subject, entry.author, entry.date.slice(0, 10), snapshotDateLabel(entry.date, $displayLanguage)].some(
          (field) => field?.toLocaleLowerCase().includes(term),
        ),
      )
    : log;
});
let selectedGroupIds = $state<string[]>([]);
let commitMessage = $state("");
let messageExpanded = $state(true);
let changesExpanded = $state(true);
let repositoryExpanded = $state(false);
let expandedHistoryHash = $state<string | null>(null);
let historyMessages = $state<Record<string, string>>({});
let historyMessageLoading = $state<string | null>(null);
let busy = $state(false);
let loading = $state(false);
let loadError = $state("");
let previewError = $state("");
let mergeMessage = $state($ui("Merge project changes"));
let conflicts = $derived(status?.unmerged_paths ?? []);
let blocked = $derived(busy || loading || !preflight?.ready);
let remoteModalOpen = $state(false);
let remoteModalMode = $state<RemoteModalMode>("add");
let remoteName = $state("");
let remoteUrl = $state("");
let remoteError = $state("");
let editingRemoteName = $state<string | null>(null);
let remoteRequest = $state<{ id: string; action: "backup" | "check"; stopping: boolean } | null>(null);
let backups = $derived($backupView.root === projectId ? $backupView.status : null);
let automatic = $derived(backups?.automatic);
let backupBusy = $derived($backupView.root === projectId && $backupView.running);
let destinationResult = $state<{ name: string; message: string; failed: boolean } | null>(null);
const checkMessages: Record<GitDestinationState, string> = {
  empty: "No references advertised. The destination appears empty.",
  newBranch: "This branch does not exist there. Pushing would create it alongside existing history.",
  sameTip: "The destination branch points to the latest local snapshot.",
  behindLocal: "The destination branch is behind this device.",
  differentHistory:
    "The destination has history this device cannot confirm as an ancestor. Review it in Git before pushing.",
};
let selectedCommit = $state<string | null>(null);
let selectedCommitMessage = $state("");
let snapshotChanges = $state<GitChange[]>([]);
let recoveryUpstream = $state<GitUpstream | null>(null);
let refreshToken = 0;
let snapshotLoadToken = 0;
let diffRequestToken = 0;
let historyMessageToken = 0;
let busyDepth = 0;
let selectionProjectId: string | null = null;
let remoteDialog = $state<HTMLElement | null>(null);
let confirmationDialog = $state<HTMLElement | null>(null);
let snapshotDialog = $state<HTMLElement | null>(null);
let selectedChangePath = $state<string | null>(null);
let changeDiff = $state("");
let diffLoading = $state(false);
let aiMessageToken = 0;
let aiMessageNotice = $state("");
let aiMessagePaths: string[] = [];
let aiMessageBusy = $state(false);
let aiMessageRequestId = $state<string | null>(null);
let aiMessageBase = $state("");
let aiMessageStream = $state("");
let aiMessageLastSequence = $state(-1);
let aiMessageUnlisten: (() => void) | null = null;
let wrapDiffLines = $state(false);
let expandedSnapshotGroups = $state<string[]>([]);
let snapshotChangeGroups = $derived(groupSnapshotChanges(snapshotChanges, $ui));
let commitMessageTitle = $derived(snapshotMessageTitle(commitMessage));
let commitMessageBody = $derived(snapshotMessageBody(commitMessage));
let diffLines = $derived(
  changeDiff
    .split("\n")
    .filter((line) => !isDiffMetadata(line))
    .map((line) => formatDiffLineForDisplay(selectedChangePath, line)),
);
type RemoteAction = "enable" | "check" | "backup" | "push" | "rewrite" | "restore";
type GitConfirmation = {
  title: string;
  message: string;
  confirmLabel: string;
  run: () => Promise<boolean>;
  squash?: boolean;
  transfer?: { destination: GitDestination; action: RemoteAction };
};
let confirmation = $state<GitConfirmation | null>(null);
let confirmationBusy = $state(false);
let squashMessage = $state($ui("Consolidate snapshot history"));

function notifyStatus(nextStatus: GitStatus | null) {
  status = nextStatus;
  onStatusChange?.(nextStatus);
}

function trapModalFocus(event: KeyboardEvent, dialog: HTMLElement | null) {
  if (event.key !== "Tab" || !dialog) return;
  const focusable = [
    ...dialog.querySelectorAll<HTMLElement>(
      'button:not(:disabled), input:not(:disabled), textarea:not(:disabled), select:not(:disabled), [href], [tabindex]:not([tabindex="-1"])',
    ),
  ].filter((element) => !element.hasAttribute("hidden"));
  if (focusable.length === 0) {
    event.preventDefault();
    dialog.focus();
    return;
  }
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

$effect(() => {
  remoteDialog?.querySelector<HTMLInputElement>("input")?.focus();
});

$effect(() => {
  confirmationDialog?.querySelector<HTMLButtonElement>("#git-confirm-cancel")?.focus();
});

$effect(() => {
  snapshotDialog?.querySelector<HTMLButtonElement>("#git-snapshot-close")?.focus();
});

$effect(() => {
  const anyOpen = remoteModalOpen || confirmation !== null || selectedCommit !== null;
  if (!anyOpen) return;
  const onKey = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    if (remoteRequest) cancelRemoteRequest();
    else if (confirmation && !confirmationBusy) closeConfirmation();
    else if (remoteModalOpen) closeRemoteModal();
    else if (selectedCommit) closeSnapshotModal();
  };
  window.addEventListener("keydown", onKey, true);
  return () => window.removeEventListener("keydown", onKey, true);
});

async function withBusy<T>(label: string, run: () => Promise<T>) {
  busyDepth += 1;
  busy = true;
  onBusyMessage?.(label);
  try {
    return await run();
  } catch (cause) {
    onError(friendly(cause));
    return undefined;
  } finally {
    busyDepth = Math.max(0, busyDepth - 1);
    busy = busyDepth > 0;
    if (!busy) onBusyMessage?.("");
  }
}

async function prepareWrite() {
  if (!beforeWrite) return true;
  try {
    if (await beforeWrite()) return true;
    onError("Save pending edits in both editor groups before continuing.");
    return false;
  } catch (cause) {
    onError(friendly(cause));
    return false;
  }
}

function clearAiMessageListener() {
  aiMessageUnlisten?.();
  aiMessageUnlisten = null;
}

function handleAiMessageEvent(event: AiStreamEvent) {
  // The same buffered event can also arrive through the live listener. The
  // sequence guard prevents polling from duplicating streamed text or
  // finalizing the request twice.
  if (event.sequence <= aiMessageLastSequence) return;
  aiMessageLastSequence = event.sequence;

  if (event.phase === "delta" && event.delta) {
    aiMessageStream += event.delta;
    commitMessage = appendAiMessage(aiMessageBase, aiMessageStream);
  }
  if (event.phase === "completed") {
    // Normally the terminal output and deltas contain the same response. If
    // a provider's terminal event is truncated, retain the fuller streamed
    // response so comment paragraphs are not lost at completion.
    const terminalText = event.output ?? "";
    const finalText = terminalText.length >= aiMessageStream.length ? terminalText : aiMessageStream;
    commitMessage = appendAiMessage(aiMessageBase, formatSnapshotMessage(finalText));
    if (commitMessage.trim()) messageExpanded = false;
    aiMessageBusy = false;
    aiMessageRequestId = null;
    clearAiMessageListener();
  } else if (event.phase === "failed" || event.phase === "cancelled" || event.phase === "deadline_exceeded") {
    const partialText = event.output ?? aiMessageStream;
    commitMessage =
      event.phase === "deadline_exceeded" && partialText
        ? appendAiMessage(aiMessageBase, formatSnapshotMessage(partialText))
        : aiMessageBase;
    if (event.phase === "deadline_exceeded" && commitMessage.trim()) messageExpanded = false;
    aiMessageBusy = false;
    aiMessageRequestId = null;
    clearAiMessageListener();
    if (event.phase === "deadline_exceeded" && partialText) {
      onError($ui("AI generation reached its time limit. The partial snapshot message is preserved."));
    } else if (event.phase !== "cancelled") {
      aiMessageNotice = providerError(event.error || "Could not generate a snapshot message.");
    }
  }
}

function appendAiMessage(base: string, generated: string) {
  const cleanBase = formatSnapshotMessage(base);
  const cleanGenerated = formatSnapshotMessage(generated);
  return cleanGenerated ? (cleanBase ? `${cleanBase}\n\n${cleanGenerated}` : cleanGenerated) : cleanBase;
}

async function generateAiMessage() {
  if (!aiEnabled || !projectId || aiMessageBusy || !preflight?.ready || selectedPaths.length === 0) return;
  const token = ++aiMessageToken;
  const root = projectId;
  const paths = [...selectedPaths];
  aiMessagePaths = paths;
  aiMessageNotice = "";
  const current = () => token === aiMessageToken && projectId === root && aiMessageBusy && selectionMatchesRequest();
  aiMessageBusy = true;
  aiMessageBase = commitMessage;
  aiMessageStream = "";
  aiMessageLastSequence = -1;
  try {
    const selectedGroups = changeGroups.filter((group) => selectedGroupIds.includes(group.id));
    const diff = await project.gitWorktreeDiff(paths);
    if (!current()) return;
    const readableDiff = diff
      .split("\n")
      .filter((line) => !isDiffMetadata(line))
      .join("\n")
      .trim();
    const changeLabels = selectedGroups
      .map(
        (group) =>
          `${group.title} (${group.subtitle})\n${group.paths.map((path) => `Changed: ${snapshotChangeLabel(path)}`).join("\n")}`,
      )
      .join("\n\n");
    const previousMessages = log
      .map((entry) => entry.subject.trim())
      .filter(Boolean)
      .slice(0, 5);
    const context = [
      "CONFIRMED SNAPSHOT CHANGES",
      "The labels below identify the affected entities and file roles. The diff is the actual selected project change.",
      changeLabels,
      "ACTUAL DIFF\n" + readableDiff,
      ...(previousMessages.length > 0
        ? [
            "PREVIOUS SNAPSHOT MESSAGES",
            "Use these project-authored messages as style examples only; do not copy their facts:",
            previousMessages.map((message) => `- ${message}`).join("\n"),
          ]
        : []),
    ].join("\n\n");
    const instruction =
      aiInstruction.trim() ||
      "Write a concise snapshot message from the confirmed changes. Put a title of 72 characters or fewer on the first line. Optionally add the comment body after a newline; never combine them on one line. Use plain text without labels, Markdown, bullets, paths, UUIDs, hashes, or internal identifiers.";
    // Keep the selected diff out of project search and embedding requests.
    const requestId = await project.aiGenerateText(root, instruction, context, undefined, undefined, 0, false);
    if (!current()) {
      void project.aiCancelText(requestId).catch(() => undefined);
      return;
    }
    aiMessageRequestId = requestId;
    const handle = (event: AiStreamEvent) => {
      if (current() && aiMessageRequestId === requestId && event.requestId === requestId) handleAiMessageEvent(event);
    };
    const unlisten = await listen<AiStreamEvent>(`ai-stream:${requestId}`, (event) => {
      handle(event.payload);
    });
    if (!current()) {
      unlisten();
      return;
    }
    aiMessageUnlisten = unlisten;
    for (const event of await project.aiPollText(requestId)) handle(event);
  } catch (cause) {
    if (!current()) return;
    cancelAiMessage();
    aiMessageNotice = providerError(friendly(cause));
  }
}

function cancelAiMessage() {
  aiMessageToken += 1;
  clearAiMessageListener();
  if (aiMessageRequestId) void project.aiCancelText(aiMessageRequestId).catch(() => undefined);
  if (aiMessageBusy) commitMessage = aiMessageBase;
  aiMessageBusy = false;
  aiMessageRequestId = null;
}

function snapshotGroupExpanded(label: string) {
  return expandedSnapshotGroups.includes(label);
}

function toggleSnapshotGroup(label: string) {
  expandedSnapshotGroups = snapshotGroupExpanded(label)
    ? expandedSnapshotGroups.filter((item) => item !== label)
    : [...expandedSnapshotGroups, label];
}

let changeGroups = $derived(buildChangeGroups(preflight?.staging_paths ?? [], entities, $ui));

let selectedPaths = $derived(selectedPathsFromGroups(selectedGroupIds, changeGroups));
let selectedFileCount = $derived(selectedPaths.length);

function selectionMatchesRequest() {
  return (
    aiEnabled &&
    aiMessagePaths.length === selectedPaths.length &&
    aiMessagePaths.every((path, i) => path === selectedPaths[i])
  );
}

// Invalidate the listener and any outstanding start/poll even before the next token arrives.
$effect(() => {
  if (!aiMessageBusy || selectionMatchesRequest()) return;
  untrack(cancelAiMessage);
  aiMessageNotice = aiEnabled
    ? "The file selection changed. Generate a new message for the selected files."
    : "AI was disabled. The generated message was discarded.";
});
let totalChangeCount = $derived(preflight?.staging_paths.length ?? 0);
const partial = $derived(selectedFileCount > 0 && selectedFileCount < totalChangeCount);

// Only proposed selections may use today's entry names. Historical warnings
// must stay meaningful even after a rename or deletion.
const liveNames = $derived(new Map(entities.map((entity) => [entity.id, entity.name])));
function selectionIssue(issue: string) {
  return issue.replace(/\b[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}\b/gi, (id) =>
    liveNames.has(id) ? "“" + liveNames.get(id) + "”" : id,
  );
}

function inspect(hash: string | null, paths: string[], done: (result: Inspection) => void) {
  const requestId = crypto.randomUUID();
  const root = projectId;
  let active = true;
  let pending = false;
  async function run() {
    pending = true;
    try {
      const issues = await project.gitInspectSnapshot(root, requestId, hash, paths);
      if (active) done({ issues, failed: false });
    } catch (cause) {
      if (active) done({ issues: [friendly(cause)], failed: true });
    } finally {
      pending = false;
    }
  }
  // Coalesce rapid checkbox changes before copying a large project.
  const timer = hash ? undefined : setTimeout(run, 180);
  if (hash) void run();
  return () => {
    active = false;
    clearTimeout(timer);
    if (pending) void project.gitCancelSnapshot(requestId).catch(() => {});
  };
}

$effect(() => {
  subset = null;
  acceptIncomplete = false;
  if (partial && preflight?.ready) return inspect(null, [...selectedPaths], (result) => (subset = result));
});

$effect(() => {
  const hash = expandedHistoryHash;
  inspecting = hash ?? "";
  if (hash)
    return inspect(hash, [], (result) => {
      inspected[hash] = result;
      inspecting = "";
    });
});

const pushHead = $derived.by(() => {
  const transfer = confirmation?.transfer;
  return transfer?.action === "backup" || transfer?.action === "push" || transfer?.action === "rewrite"
    ? transfer.destination.head
    : null;
});

$effect(() => {
  pushInspection = null;
  if (pushHead) return inspect(pushHead, [], (result) => (pushInspection = result));
});

let snapshotBlockReason = $derived(
  !preflight?.ready
    ? $ui("Resolve the snapshot diagnostics before continuing.")
    : selectedPaths.length === 0
      ? $ui("Select at least one change.")
      : partial && !subset
        ? $ui("Checking selected files…")
        : partial && subset?.issues.length && !acceptIncomplete
          ? $ui("Review the incomplete selection.")
          : !commitMessage.trim()
            ? $ui("Add a snapshot message.")
            : "",
);

function groupIsSelected(groupId: string) {
  return selectedGroupIds.includes(groupId);
}

function toggleGroup(groupId: string) {
  selectedGroupIds = selectedGroupIds.includes(groupId)
    ? selectedGroupIds.filter((id) => id !== groupId)
    : [...selectedGroupIds, groupId];
}

function selectAllGroups() {
  selectedGroupIds = changeGroups.map((group) => group.id);
}

function clearGroups() {
  selectedGroupIds = [];
}

function toggleMessageEditor() {
  if (!commitMessage.trim()) {
    messageExpanded = true;
    return;
  }
  messageExpanded = !messageExpanded;
}

async function toggleHistoryMessage(hash: string) {
  if (expandedHistoryHash === hash) {
    expandedHistoryHash = null;
    return;
  }
  expandedHistoryHash = hash;
  if (historyMessages[hash] !== undefined) return;

  const token = ++historyMessageToken;
  historyMessageLoading = hash;
  try {
    const message = await project.gitShowMessage(hash);
    if (token === historyMessageToken && expandedHistoryHash === hash) {
      historyMessages = { ...historyMessages, [hash]: message };
    }
  } catch (cause) {
    if (token === historyMessageToken) onError(friendly(cause));
  } finally {
    if (token === historyMessageToken) historyMessageLoading = null;
  }
}

function askConfirmation(
  title: string,
  message: string,
  confirmLabel: string,
  run: () => Promise<boolean>,
  squash = false,
) {
  confirmation = { title, message, confirmLabel, run, squash };
}

function closeConfirmation() {
  if (confirmationBusy) return;
  confirmation = null;
}

async function runConfirmation() {
  const action = confirmation;
  if (!action || confirmationBusy) return;
  confirmationBusy = true;
  try {
    const completed = await action.run();
    if (completed) confirmation = null;
  } finally {
    confirmationBusy = false;
  }
}

function syncSelectedGroups(groups: ChangeGroup[], previousSelected: string[]) {
  const allowed = new Set(groups.map((group) => group.id));
  return previousSelected.filter((id) => allowed.has(id));
}

function resetProjectState() {
  cancelRemoteRequest();
  snapshotLoadToken += 1;
  diffRequestToken += 1;
  historyMessageToken += 1;
  cancelAiMessage();
  aiMessageNotice = "";
  // Reset this panel's draft without invalidating Overview's last successful
  // read. The shell clears shared status when it changes projects.
  status = null;
  preflight = null;
  remotes = [];
  entities = [];
  log = [];
  reader = null;
  returnFocus = null;
  historyQuery = "";
  unavailable = [];
  inspected = {};
  hasOlder = false;
  snapshotResult = "";
  signingFailed = false;
  selectedGroupIds = [];
  selectionProjectId = null;
  commitMessage = "";
  mergeMessage = $ui("Merge project changes");
  messageExpanded = true;
  changesExpanded = true;
  repositoryExpanded = false;
  expandedHistoryHash = null;
  historyMessages = {};
  historyMessageLoading = null;
  recoveryUpstream = null;
  selectedCommit = null;
  selectedCommitMessage = "";
  selectedChangePath = null;
  changeDiff = "";
  snapshotChanges = [];
  expandedSnapshotGroups = [];
  closeRemoteModal();
  destinationResult = null;
  confirmation = null;
}

async function refresh(resetSelection = false, expectedProjectId = projectId, expectedOpen = projectOpen) {
  const token = ++refreshToken;
  let historyRead = false;
  destinationResult = null;
  previewToken++;
  previewPath = "";
  previewText = "";
  loadingOlder = false;
  loading = true;
  loadError = "";
  previewError = "";
  preflight = null;
  try {
    const nextTool = await project.gitToolInfo();
    if (token !== refreshToken || expectedProjectId !== projectId) return;
    tool = nextTool;
    if (!expectedOpen) return;
    if (!nextTool.available) {
      notifyStatus(null);
      return;
    }

    const nextStatus = await project.gitStatus(true);
    if (token !== refreshToken || expectedProjectId !== projectId) return;
    historyRead = true;
    notifyStatus(nextStatus);
    void refreshBackup(expectedProjectId);
    if (nextStatus.repository) {
      const [nextPreflight, nextRemotes, nextLog, nextEntities] = await Promise.all([
        nextStatus.unmerged_paths.length
          ? null
          : project.gitStagingPreview().catch((cause) => {
              if (token === refreshToken && expectedProjectId === projectId) previewError = friendly(cause);
              return null;
            }),
        project.gitRemoteList(),
        project.gitLog(),
        project.listEntities(),
      ]);
      if (token !== refreshToken || expectedProjectId !== projectId) return;
      preflight = nextPreflight;
      remotes = nextRemotes;
      log = nextLog;
      hasOlder = nextLog.length === 50;
      entities = nextEntities;
      const groups = buildChangeGroups(nextPreflight?.staging_paths ?? [], nextEntities, $ui);
      if (resetSelection || selectionProjectId !== expectedProjectId) {
        selectedGroupIds = groups.map((group) => group.id);
        selectionProjectId = expectedProjectId;
      } else {
        selectedGroupIds = syncSelectedGroups(groups, selectedGroupIds);
      }
    } else {
      preflight = null;
      remotes = [];
      entities = [];
      log = [];
      selectedGroupIds = [];
      selectionProjectId = expectedProjectId;
    }
  } catch (cause) {
    if (token === refreshToken && expectedProjectId === projectId) {
      if (!historyRead) notifyStatus(null);
      loadError = friendly(cause);
    }
  } finally {
    if (token === refreshToken) loading = false;
  }
}

$effect(() => {
  const expectedOpen = projectOpen;
  const expectedProjectId = projectId;
  refreshToken += 1;
  loadError = "";
  untrack(resetProjectState);
  void refresh(true, expectedProjectId, expectedOpen);
});

async function olderHistory() {
  if (loadingOlder || loading || !log.length) return;
  const id = refreshToken;
  loadingOlder = true;
  try {
    const next = await project.gitLog(log[0].hash, log.length);
    if (id !== refreshToken) return;
    log = [...log, ...next];
    hasOlder = next.length === 50;
  } catch (cause) {
    if (id === refreshToken) onError(friendly(cause));
  } finally {
    if (id === refreshToken) loadingOlder = false;
  }
}

async function previewFile(path: string) {
  const request = ++previewToken;
  previewPath = previewPath === path ? "" : path;
  if (!previewPath) return;
  previewText = $ui("Loading changes…");
  try {
    const diff = await project.gitWorktreeDiff([path]);
    if (request !== previewToken) return;
    previewText =
      diff
        .split("\n")
        .filter((line) => !isDiffMetadata(line))
        .map((line) => formatDiffLineForDisplay(path, line))
        .join("\n")
        .trimEnd() || $ui("No text preview available.");
  } catch (cause) {
    if (request === previewToken) previewText = friendly(cause);
  }
}

async function restoreHistoryFocus() {
  const button = returnFocus;
  returnFocus = null;
  await tick();
  button?.focus({ preventScroll: true });
}

function askResolve(path: string, token: string, choice: "current" | "incoming" | "working") {
  const titles = {
    current: $ui("Use the current version?"),
    incoming: $ui("Use the incoming version?"),
    working: $ui("Use the working version?"),
  };
  askConfirmation(
    titles[choice],
    $ui(
      "Replace and stage {0}. Daena saves all three versions in .daena/conflicts/ first. This leaves your live project unchanged until portable file review.",
      path,
    ),
    $ui("Save copies and stage"),
    async () => {
      await withBusy($ui("Staging resolution…"), () => project.gitResolveConflict(path, token, choice));
      await refresh(true);
      return true;
    },
  );
}

async function reviewPortable() {
  const root = projectId;
  const token = refreshToken;
  await onReviewPortable();
  if (token === refreshToken && root === projectId) await refresh(true);
}

async function finishMerge(token: string) {
  if (!(await prepareWrite())) return;
  await withBusy($ui("Finishing merge…"), async () => {
    notifyStatus(await project.gitFinishMerge(token, mergeMessage.trim()));
    mergeMessage = $ui("Merge project changes");
  });
  await refresh(true);
}

function generateMessage() {
  const selected = changeGroups.filter((group) => selectedGroupIds.includes(group.id));
  if (selected.length === 0) {
    commitMessage = "";
    messageExpanded = true;
    return;
  }
  const buckets = {
    entities: selected.filter((group) => group.kind === "entity").length,
    plugins: selected.filter((group) => group.kind === "plugin").length,
    assets: selected.filter((group) => group.kind === "asset").length,
    other: selected.filter((group) => group.kind === "project").length,
  };
  const parts = [
    buckets.entities ? $ui(buckets.entities === 1 ? "{0} entity" : "{0} entities", buckets.entities) : "",
    buckets.plugins ? $ui(buckets.plugins === 1 ? "{0} plugin" : "{0} plugins", buckets.plugins) : "",
    buckets.assets ? $ui(buckets.assets === 1 ? "{0} asset" : "{0} assets", buckets.assets) : "",
    buckets.other ? $ui("project settings") : "",
  ].filter(Boolean);
  const headline = $ui("Update {0}", parts.join($ui(", ")));
  const list = selected
    .slice(0, 12)
    .map((group) => `- ${group.title}${group.subtitle ? ` (${group.subtitle})` : ""}`)
    .join("\n");
  const more = selected.length > 12 ? `\n- ${$ui("…and {0} more", selected.length - 12)}` : "";
  commitMessage = `${headline}\n\n${list}${more}\n`;
  messageExpanded = false;
}

async function initializeGit() {
  await withBusy($ui("Enabling snapshots…"), async () => {
    notifyStatus(await project.gitInit());
    await refresh(true);
  });
}

async function commitSelected() {
  if (!preflight?.ready || snapshotBlockReason || busy || aiMessageBusy) return;
  const review = preflight.review_token;
  const paths = [...selectedPaths];
  const message = formatSnapshotMessage(commitMessage);
  snapshotResult = "";
  signingFailed = false;
  await withBusy($ui("Creating snapshot…"), async () => {
    if (!(await prepareWrite())) return;
    try {
      notifyStatus(await project.gitCommit(message, paths, review));
    } catch (cause) {
      if (!/failed to sign (?:the )?data|cannot run gpg|couldn.t load public key/i.test(friendly(cause))) throw cause;
      signingFailed = true;
      return;
    }
    snapshotResult = $ui("Saved “{0}” locally.", snapshotMessageTitle(message));
    historyQuery = "";
    commitMessage = "";
    messageExpanded = true;
  });
  await refresh();
}

function askSuperSquash() {
  if (!preflight?.ready || preflight.staging_paths.length > 0 || log.length < 2) return;
  squashMessage = $ui("Consolidate snapshot history");
  askConfirmation(
    $ui("Keep only the latest snapshot?"),
    $ui(
      "This permanently replaces the snapshot history with one snapshot representing the latest committed state. All earlier snapshots will be pruned. Remote history may diverge and require an explicit force-push with lease.",
    ),
    $ui("Keep latest snapshot"),
    async () => {
      if (!(await prepareWrite())) return false;
      const completed = await withBusy($ui("Squashing snapshots…"), async () => {
        const result = await project.gitSuperSquash(squashMessage.trim() || "Consolidate snapshot history");
        notifyStatus(result.status);
        recoveryUpstream = result.divergedFromUpstream ? result.upstream : null;
        closeSnapshotModal();
        await refresh();
        if (result.divergedFromUpstream) recoveryUpstream = result.upstream;
        return true;
      });
      return completed === true;
    },
    true,
  );
}

function openAddRemoteModal() {
  remoteModalMode = "add";
  editingRemoteName = null;
  remoteName = remotes.length === 0 ? "origin" : "";
  remoteUrl = "";
  remoteModalOpen = true;
}

function openEditRemoteModal(remote: GitRemote) {
  remoteModalMode = "edit";
  editingRemoteName = remote.name;
  remoteName = remote.name;
  remoteUrl = remote.fetchUrl;
  remoteModalOpen = true;
}

function closeRemoteModal() {
  remoteModalOpen = false;
  remoteError = "";
  editingRemoteName = null;
  remoteName = "";
  remoteUrl = "";
}

async function submitRemoteModal() {
  const name = editingRemoteName ?? remoteName.trim();
  const url = remoteUrl.trim();
  if (busy || !url || !name) return;
  const root = projectId;
  destinationResult = null;
  remoteError = "";
  await withBusy($ui("Saving destination…"), async () => {
    try {
      const saved =
        remoteModalMode === "add" ? await project.gitRemoteAdd(name, url) : await project.gitRemoteSetUrl(name, url);
      if (root !== projectId) return;
      remotes = saved;
      await refreshBackup(root);
      closeRemoteModal();
    } catch (cause) {
      if (root === projectId) remoteError = friendly(cause);
    }
  });
}

function removeRemote(name: string) {
  askConfirmation(
    $ui("Remove {0}?", name),
    $ui("This removes the remote from this repository. It does not delete anything from the remote server."),
    $ui("Remove remote"),
    async () => {
      const completed = await withBusy($ui("Removing remote…"), async () => {
        remotes = await project.gitRemoteRemove(name);
        await refreshBackup(projectId);
        destinationResult = null;
        return true;
      });
      return completed === true;
    },
  );
}

function cancelRemoteRequest() {
  if (!remoteRequest || remoteRequest.stopping) return;
  const id = remoteRequest.id;
  remoteRequest.stopping = true;
  void project.gitCancelSnapshot(id).catch((cause) => {
    if (remoteRequest?.id === id) {
      remoteRequest.stopping = false;
      onError(friendly(cause));
    }
  });
}

async function runRemoteRequest(destination: GitDestination, action: "check" | "backup", current: () => boolean) {
  const id = crypto.randomUUID();
  remoteRequest = { id, action, stopping: false };
  const name = destination.remote.name;
  try {
    if (action === "backup") {
      const hash = await project.gitBackupNow(destination, id).finally(() => refreshBackup(destination.projectRoot));
      if (!current() || remoteRequest.stopping) return;
      if (hash !== destination.head) throw new Error($ui("Backup unconfirmed. Review the destination and retry."));
    } else {
      const result = await project.gitCheckDestination(destination, id);
      if (current() && !remoteRequest.stopping)
        destinationResult = { name, message: $ui(checkMessages[result]), failed: false };
    }
  } catch (cause) {
    if (!remoteRequest?.stopping) throw cause;
  } finally {
    if (remoteRequest?.id === id) {
      if (current() && remoteRequest.stopping)
        destinationResult = {
          name,
          message:
            action === "check"
              ? $ui("Destination check cancelled. No snapshots were sent.")
              : $ui(
                  "Backup stopped. The server may have received the snapshot. Back up now will check before sending it again.",
                ),
          failed: action === "backup",
        };
      remoteRequest = null;
    }
  }
}

function reviewDestination(remote: GitRemote, action: RemoteAction) {
  const branch = status?.branch;
  if (!branch || remote.blockedReason || busy || loading) return;
  const recovery = action === "rewrite" || action === "restore" ? recoveryUpstream : null;
  const destination: GitDestination = {
    projectRoot: projectId,
    branch,
    head: log[0]?.hash ?? null,
    remote: $state.snapshot(remote),
    recovery: $state.snapshot(recovery),
  };
  const copy = {
    check: [
      $ui("Check this destination?"),
      $ui(
        "Git will read the references advertised at the push address. This sends no snapshots and does not test write access.",
      ),
      $ui("Check destination"),
    ],
    enable: [
      $ui("Back up after each snapshot?"),
      $ui(
        "On this device, Daena will send future eligible snapshots to this branch and retry interrupted uploads while the project is open. Unsnapshotted edits stay local. This does not pull changes.",
      ),
      $ui("Enable automatic backup"),
    ],
    backup: [
      $ui("Back up this snapshot?"),
      $ui(
        "Daena will check the snapshot and its history, upload committed changes if needed, then verify the remote branch. Later edits stay on this device.",
      ),
      $ui("Back up now"),
    ],
    push: [
      $ui("Push local snapshots?"),
      $ui(
        "Send the committed history through the latest snapshot. Changes since that snapshot stay on this device. This Git push skips backup verification.",
      ),
      $ui("Push snapshots"),
    ],
    rewrite: [
      $ui("Rewrite the remote history?"),
      $ui("This replaces the remote branch with local history if the remote tip still matches the recovery point."),
      $ui("Force-push with lease"),
    ],
    restore: [
      $ui("Restore from the remote?"),
      $ui("This discards the local hard-reset state and rebuilds the project index from the upstream remote."),
      $ui("Restore from remote"),
    ],
  }[action];
  const token = refreshToken;
  confirmation = {
    title: copy[0],
    message: copy[1],
    confirmLabel: copy[2],
    transfer: { destination, action },
    run: async () => {
      const current = () => token === refreshToken && projectId === destination.projectRoot;
      if (!current()) return true;
      if (action === "restore" && (!(await prepareWrite()) || !current())) return false;
      destinationResult = null;
      const label = {
        check: $ui("Checking destination…"),
        backup: $ui("Backing up snapshot…"),
        enable: $ui("Enabling automatic backup…"),
        restore: $ui("Restoring from remote…"),
        push: $ui("Pushing snapshots…"),
        rewrite: $ui("Pushing snapshots…"),
      }[action];
      await withBusy(label, async () => {
        try {
          if (action === "enable") {
            await setAutomaticBackup(destination.projectRoot, destination);
            return;
          }
          if (action === "check" || action === "backup") {
            await runRemoteRequest(destination, action, current);
            return;
          }
          const next =
            action === "restore"
              ? (await project.gitRestoreFromUpstream(destination)).status
              : await project.gitPush(destination, action === "rewrite");
          if (!current()) return;
          notifyStatus(next);
          if (recovery) recoveryUpstream = null;
          await refresh();
          if (projectId === destination.projectRoot)
            destinationResult = {
              name: remote.name,
              message:
                action === "restore"
                  ? $ui("Restored from the upstream branch.")
                  : $ui("Git reported a successful push."),
              failed: false,
            };
        } catch (cause) {
          if (current()) {
            destinationResult = { name: remote.name, message: friendly(cause), failed: true };
            if (recovery) onError(friendly(cause));
          }
        }
      });
      return true;
    },
  };
}

function reviewRecovery(action: "rewrite" | "restore") {
  const remote = remotes.find((item) => item.name === recoveryUpstream?.remote);
  if (!remote || remote.blockedReason) {
    onError(remote?.blockedReason ?? $ui("Refresh Snapshots and check the upstream destination."));
    return;
  }
  reviewDestination(remote, action);
}

async function openDownload() {
  try {
    await project.openExternalUrl("https://git-scm.com/downloads");
  } catch (cause) {
    onError(friendly(cause));
  }
}

async function selectCommit(hash: string) {
  if (selectedCommit === hash) return;
  const loadToken = ++snapshotLoadToken;
  let firstChangedPath: string | null = null;
  selectedCommit = hash;
  selectedCommitMessage = "";
  selectedChangePath = null;
  changeDiff = "";
  snapshotChanges = [];
  await withBusy($ui("Loading snapshot…"), async () => {
    const [message, changes] = await Promise.all([
      historyMessages[hash] !== undefined ? Promise.resolve(historyMessages[hash]) : project.gitShowMessage(hash),
      project.gitShowChanges(hash),
    ]);
    if (loadToken === snapshotLoadToken && selectedCommit === hash) {
      selectedCommitMessage = message;
      historyMessages = { ...historyMessages, [hash]: message };
      snapshotChanges = changes;
      const groups = groupSnapshotChanges(changes, $ui);
      expandedSnapshotGroups = groups[0] ? [groups[0].id] : [];
      firstChangedPath = changes[0]?.path ?? null;
    }
  });
  if (firstChangedPath && loadToken === snapshotLoadToken && selectedCommit === hash) {
    await selectSnapshotChange(firstChangedPath);
  }
}

function closeSnapshotModal() {
  snapshotLoadToken += 1;
  diffRequestToken += 1;
  selectedCommit = null;
  selectedCommitMessage = "";
  selectedChangePath = null;
  changeDiff = "";
  snapshotChanges = [];
  expandedSnapshotGroups = [];
  diffLoading = false;
  void restoreHistoryFocus();
}

async function selectSnapshotChange(path: string) {
  if (!selectedCommit) return;
  const token = ++diffRequestToken;
  const commit = selectedCommit;
  const selectedPath = path;
  selectedChangePath = path;
  diffLoading = true;
  try {
    const diff = await project.gitShowDiff(commit, selectedPath);
    if (token === diffRequestToken && selectedCommit === commit && selectedChangePath === selectedPath) {
      changeDiff = diff;
    }
  } catch (cause) {
    if (token === diffRequestToken && selectedCommit === commit && selectedChangePath === selectedPath) {
      onError(friendly(cause));
      changeDiff = "";
    }
  } finally {
    if (token === diffRequestToken) diffLoading = false;
  }
}

function askReset(hash: string) {
  askConfirmation(
    $ui("Hard-reset to {0}?", hash),
    $ui("This discards later commits and all uncommitted changes. Remotes may diverge and need recovery afterward."),
    $ui("Hard-reset to snapshot"),
    async () => {
      if (!(await prepareWrite())) return false;
      const completed = await withBusy($ui("Restoring snapshot…"), async () => {
        const result = await project.gitResetHard(hash);
        notifyStatus(result.status);
        recoveryUpstream = result.divergedFromUpstream ? result.upstream : null;
        selectedCommit = null;
        await refresh();
        if (result.divergedFromUpstream) recoveryUpstream = result.upstream;
        return true;
      });
      return completed === true;
    },
  );
}

onDestroy(() => {
  cancelRemoteRequest();
  refreshToken += 1;
  snapshotLoadToken += 1;
  diffRequestToken += 1;
  previewToken++;
  cancelAiMessage();
});
</script>

<div class="git-settings">
  <ProjectSectionHeading
    title={$ui("Snapshots")}
    description={$ui("Save versions on this device. Explore an earlier snapshot without changing the live project.")} />
  {#if status?.repository}
    <div class="hero-stats" aria-label={$ui("Snapshot summary")}>
      <span class="stat-pill"
        ><GitBranch size={12} strokeWidth={1.8} aria-hidden="true" />
        {status?.branch || $ui("Detached HEAD")}</span>
      <span class="stat-pill"
        ><History size={12} strokeWidth={1.8} aria-hidden="true" />
        {hasOlder ? $ui("{0}+ snapshots", log.length) : $ui("{0} snapshots", log.length)}</span>
      <span class="stat-pill"
        ><Cable size={12} strokeWidth={1.8} aria-hidden="true" />
        {$ui(remotes.length === 1 ? "{0} remote" : "{0} remotes", remotes.length)}</span>
    </div>
  {/if}

  {#if !projectOpen || tool === null || !tool.available}
    <section class="git-block elevated">
      <div class="block-heading">
        <div class="heading-left">
          <span class="heading-icon"><DatabaseZap size={14} strokeWidth={1.8} aria-hidden="true" /></span>
          <h3>{$ui("Version control")}</h3>
        </div>
        <span class="block-hint">{$ui("Git availability")}</span>
      </div>
      {#if tool === null}
        <p class="settings-empty">{$ui("Checking Git…")}</p>
      {:else if tool.available}
        <p class="git-tool-ok">{tool.version}</p>
      {:else}
        <p class="settings-empty">{tool.error ?? $ui("Git was not found on this computer.")}</p>
        <button type="button" class="primary-button" onclick={() => void openDownload()}>{$ui("Download Git")}</button>
      {/if}
    </section>
  {/if}

  {#if !projectOpen}
    <div class="empty-inline">
      <GitBranch size={16} strokeWidth={1.7} aria-hidden="true" />
      <div>
        <strong>{$ui("Open a project to manage snapshots")}</strong><span
          >{$ui("Snapshots, remotes, and history are per-project.")}</span>
      </div>
    </div>
  {:else if tool && !tool.available}
    <div class="empty-inline">
      <DatabaseZap size={16} strokeWidth={1.7} aria-hidden="true" />
      <div>
        <strong>{$ui("Git not available")}</strong><span>{$ui("Install Git to save snapshots for this project.")}</span>
      </div>
    </div>
  {:else if loading && !status}
    <div class="empty-inline" role="status">
      <GitBranch size={16} strokeWidth={1.7} aria-hidden="true" />
      <div>
        <strong>{$ui("Loading snapshots…")}</strong><span
          >{$ui("Reading repository status and canonical changes.")}</span>
      </div>
    </div>
  {:else if loadError && !status}
    <div class="empty-inline load-error" role="alert">
      <GitBranch size={16} strokeWidth={1.7} aria-hidden="true" />
      <div>
        <strong>{$ui("Could not load snapshots")}</strong><span>{$nativeErrorText(loadError)}</span>
        <button type="button" class="quiet-button inline-retry" onclick={() => void refresh()}
          >{$ui("Try again")}</button>
      </div>
    </div>
  {:else if status && !status.repository}
    <div class="snapshot-setup">
      <span>{$ui("Enable snapshots to start versioning this project.")}</span>
      <button type="button" class="primary-button" disabled={busy} onclick={() => void initializeGit()}>
        {$ui("Enable snapshots")}
      </button>
    </div>
  {:else if status}
    {#if loadError}
      <div class="inline-warning" role="alert">
        <span>{$nativeErrorText(loadError)}</span>
        <button type="button" class="quiet-button" disabled={loading} onclick={() => void refresh()}
          >{$ui("Try again")}</button>
      </div>
    {/if}
    <section class="git-overview elevated" aria-label={$ui("Repository status")}>
      <div>
        <span class="panel-kicker">{$ui("REPOSITORY")}</span>
        <strong>{status.branch || $ui("Detached HEAD")}</strong>
        <small
          >{conflicts.length
            ? $ui("Resolve conflicts before continuing")
            : preflight?.merge_token
              ? $ui("Merge in progress")
              : previewError || loadError
                ? $ui("Review required")
                : !preflight
                  ? $ui("Checking project files")
                  : totalChangeCount === 0
                    ? $ui("No snapshot-ready changes")
                    : $ui(
                        totalChangeCount === 1 ? "{0} snapshot-ready change" : "{0} snapshot-ready changes",
                        totalChangeCount,
                      )}</small>
      </div>
      <div class:git-overview-warn={!preflight?.ready || totalChangeCount > 0} class="git-overview-stat">
        <strong>{conflicts.length || (preflight ? totalChangeCount : "–")}</strong>
        <small
          >{conflicts.length
            ? $ui(conflicts.length === 1 ? "conflict" : "conflicts")
            : $ui(totalChangeCount === 1 ? "project change" : "project changes")}</small>
      </div>
      <button type="button" class="quiet-button" disabled={busy || loading} onclick={() => void refresh()}
        >{loading ? $ui("Refreshing…") : $ui("Refresh")}</button>
    </section>
    {#if recoveryUpstream && preflight?.ready}
      <section class="git-recovery elevated" role="status">
        <strong>{$ui("Remote history diverged after restore")}</strong>
        <p>
          {$ui(
            "Local HEAD no longer matches {0}/{1}. Force-push with lease rewrites the remote to match this snapshot. Restore from remote undoes the local hard reset using the remote tip.",
            recoveryUpstream.remote,
            recoveryUpstream.branch,
          )}
        </p>
        <div class="git-actions">
          <button type="button" class="danger-button" disabled={busy} onclick={() => reviewRecovery("rewrite")}
            >{$ui("Force-push with lease")}</button>
          <button type="button" class="primary-button" disabled={busy} onclick={() => reviewRecovery("restore")}
            >{$ui("Restore from remote")}</button>
        </div>
      </section>
    {/if}

    {#if snapshotResult}<p role="status" class="snapshot-result">{snapshotResult}</p>{/if}
    {#if conflicts.length}
      <section class="git-block elevated">
        <h3>{$ui("Resolve snapshot conflicts")}</h3>
        {#key status}
          <GitConflictReview paths={conflicts} {entities} disabled={busy || loading} resolve={askResolve} />
        {/key}
      </section>
    {:else if previewError}
      <section class="git-block elevated">
        <h3>{$ui("Review project files before continuing")}</h3>
        <p class="git-section-copy" role="alert">{$nativeErrorText(previewError)}</p>
        <p class="git-section-copy">
          {$ui(
            "If you resolved conflicts on disk, choose Use portable files to load the merged version. Keep local replaces the files on disk with your saved project. Return to Snapshots afterward to finish the merge.",
          )}
        </p>
        <div>
          <button class="primary-button" disabled={busy || loading} onclick={() => void reviewPortable()}
            >{$ui("Review portable files")}</button>
        </div>
      </section>
    {:else if preflight?.merge_token}
      {@const merge = preflight}
      <section class="git-block elevated">
        <h3>{$ui("Finish merge")}</h3>
        <p class="git-section-copy">
          {$ui(
            "Create one snapshot with both branches as parents. This includes all staged changes, including files Git merged automatically.",
          )}
        </p>
        {#if merge.diagnostics.length}
          <div class="git-diagnostics" role="alert">{merge.diagnostics.map((d) => $nativeErrorText(d)).join(" ")}</div>
        {/if}
        {#if merge.staged_paths.length}
          <ul class="merge-paths">
            {#each merge.staged_paths as path}<li>{path}</li>{/each}
          </ul>
        {:else}
          <p class="git-section-copy">
            {$ui("The merged files match the current branch. The snapshot will record the merge.")}
          </p>
        {/if}
        <label class="create-input-field">
          <span>{$ui("Merge message")}</span>
          <input class="control-field" bind:value={mergeMessage} disabled={busy} />
        </label>
        <div>
          <button
            class="primary-button"
            disabled={busy || loading || !mergeMessage.trim() || !!merge.diagnostics.length}
            onclick={() => void finishMerge(merge.merge_token!)}>{$ui("Finish merge and create snapshot")}</button>
        </div>
      </section>
    {:else if preflight}
      <section class="git-block git-create-block elevated">
        <div class="block-heading">
          <div class="heading-left">
            <span class="heading-icon"><FileText size={14} strokeWidth={1.8} aria-hidden="true" /></span>
            <h3>{$ui("Create snapshot")}</h3>
          </div>
          <span class="block-hint">{$ui("Local snapshot")}</span>
        </div>
        <p class="git-section-copy">
          {log.length
            ? $ui("Changes since “{0}” · {1}", log[0].subject, snapshotDateLabel(log[0].date, $displayLanguage))
            : $ui("Choose the files to include in your first snapshot.")}
        </p>
        {#if preflight && !preflight.ready}
          <div class="git-diagnostics" role="alert">
            <strong>{$ui("Snapshot blocked")}</strong>
            <ul>
              {#each preflight.diagnostics as diagnostic}
                <li>{$nativeErrorText(diagnostic)}</li>
              {/each}
            </ul>
          </div>
        {/if}
        {#if changeGroups.length === 0}
          <p class="settings-empty">{$ui("No project files have changed since the last snapshot.")}</p>
        {:else}
          <div class="git-disclosure">
            <button
              type="button"
              class="git-disclosure-toggle"
              aria-expanded={changesExpanded}
              onclick={() => (changesExpanded = !changesExpanded)}>
              <span class="git-disclosure-copy">
                <strong>{$ui("Changes")}</strong>
                <small
                  >{$ui(
                    totalChangeCount === 1 ? "{0} of {1} file selected" : "{0} of {1} files selected",
                    selectedFileCount,
                    totalChangeCount,
                  )}</small>
              </span>
              <span class="git-disclosure-chevron" aria-hidden="true">
                {#if changesExpanded}<ChevronDown size={16} strokeWidth={1.8} />{:else}<ChevronRight
                    size={16}
                    strokeWidth={1.8} />{/if}
              </span>
            </button>
            {#if changesExpanded}
              <div class="git-disclosure-body">
                <div class="git-change-toolbar">
                  <small>{$ui("Expand a group to inspect its files before saving.")}</small>
                  <div class="git-actions">
                    <button type="button" class="quiet-button" onclick={selectAllGroups}>{$ui("Select all")}</button>
                    <button type="button" class="quiet-button" onclick={clearGroups}>{$ui("Select none")}</button>
                  </div>
                </div>
                <ul class="git-change-list">
                  {#each changeGroups as group}
                    <li class:selected={groupIsSelected(group.id)}>
                      <label>
                        <input
                          class="choice-input"
                          type="checkbox"
                          disabled={busy}
                          checked={groupIsSelected(group.id)}
                          onchange={() => toggleGroup(group.id)} />
                        <span>
                          <strong>{group.title}</strong>
                          <small>{group.subtitle}</small>
                        </span>
                      </label>
                      <details class="file-review">
                        <summary
                          >{$ui(group.paths.length === 1 ? "{0} file" : "{0} files", group.paths.length)} · {[
                            ...new Set(group.paths.map((path) => $ui(preflight?.file_status[path] ?? ""))),
                          ].join(" / ")}</summary>
                        {#each group.paths as path}
                          <button
                            class="inspect"
                            aria-expanded={previewPath === path}
                            onclick={() => void previewFile(path)}>
                            <span>{$ui(preflight.file_status[path] ?? "")} · {snapshotChangeLabel(path)}</span>
                            <code>{path}</code>
                          </button>
                          {#if previewPath === path}<pre class="working-preview" dir="auto">{previewText}</pre>{/if}
                        {/each}
                      </details>
                    </li>
                  {/each}
                </ul>
              </div>
            {/if}
          </div>
          {#if partial}
            <div class:git-diagnostics={subset?.issues.length} class="selection-note" role="status">
              <strong>{$ui("Partial snapshot · {0} omitted", totalChangeCount - selectedFileCount)}</strong>
              {$ui("Omitted changes stay on this device.")}
              {#if !subset}
                {$ui("Checking dependencies…")}
              {:else if subset.issues.length}
                <p>
                  {subset.failed
                    ? $ui("Daena could not validate this selection.")
                    : $ui("This selection has missing links.")}
                </p>
                <ul>
                  {#each subset.issues as issue}<li>{selectionIssue($nativeErrorText(issue))}</li>{/each}
                </ul>
                <label
                  ><input class="choice-input" type="checkbox" bind:checked={acceptIncomplete} />
                  {$ui("Save anyway, even if this version cannot open independently")}</label>
              {:else}
                {$ui("No missing dependencies found.")}
              {/if}
            </div>
          {/if}
          <div class="git-commit-card">
            <button
              type="button"
              class="git-message-toggle"
              aria-expanded={messageExpanded}
              onclick={toggleMessageEditor}>
              <span class="git-disclosure-copy">
                <span>{$ui("Snapshot message")}</span>
                <strong>{commitMessageTitle || $ui("Add a message")}</strong>
                <small
                  >{commitMessageTitle
                    ? commitMessageBody
                      ? $ui("Title and notes")
                      : $ui("Title only")
                    : $ui("A short title is required")}</small>
              </span>
              <span class="git-disclosure-chevron" aria-hidden="true">
                {#if messageExpanded}<ChevronDown size={16} strokeWidth={1.8} />{:else}<ChevronRight
                    size={16}
                    strokeWidth={1.8} />{/if}
              </span>
            </button>
            {#if aiMessageNotice}<p role="alert">{$ui(aiMessageNotice)}</p>{/if}
            {#if messageExpanded}
              <label class="create-input-field git-message-field" for="git-commit-message">
                <span>{$ui("Title on the first line; optional notes below")}</span>
                <textarea
                  class="control-field"
                  id="git-commit-message"
                  rows="4"
                  bind:value={commitMessage}
                  placeholder={$ui("Describe this snapshot")}
                  disabled={busy || aiMessageBusy}></textarea>
              </label>
              <div class="git-message-actions">
                <button type="button" class="quiet-button" disabled={busy || aiMessageBusy} onclick={generateMessage}
                  >{$ui("Suggest message")}</button>
                {#if aiEnabled && (aiMessageBusy || !commitMessage.trim())}
                  <button
                    type="button"
                    class="quiet-button"
                    disabled={busy || (!aiMessageBusy && (!preflight?.ready || selectedPaths.length === 0))}
                    onclick={() => void (aiMessageBusy ? cancelAiMessage() : generateAiMessage())}>
                    {#if aiMessageBusy}<X size={14} strokeWidth={1.8} aria-hidden="true" />
                      {$ui("Cancel AI")}{:else}<Sparkles size={14} strokeWidth={1.8} aria-hidden="true" />
                      {$ui("Write with AI")}{/if}
                  </button>
                {/if}
              </div>
            {/if}
            {#if signingFailed}
              <p class="signing-error" role="alert">
                {$ui(
                  "Git could not sign this snapshot. Check that your signing program and key are available to Git. For GPG, set gpg.program to its full path in this project’s Git configuration. Then try Create snapshot again.",
                )}
              </p>
            {/if}
            <div class="git-commit-footer">
              <span class:ready={!snapshotBlockReason} role="status">
                {snapshotBlockReason ||
                  $ui(selectedFileCount === 1 ? "{0} file ready" : "{0} files ready", selectedFileCount)}
              </span>
              <button
                type="button"
                class="primary-button"
                disabled={busy || aiMessageBusy || Boolean(snapshotBlockReason)}
                onclick={() => void commitSelected()}>{$ui("Create snapshot")}</button>
            </div>
          </div>
        {/if}
      </section>
    {/if}

    <section class="git-block elevated">
      <div class="block-heading">
        <div class="heading-left">
          <span class="heading-icon"><History size={14} strokeWidth={1.8} aria-hidden="true" /></span>
          <h3>{$ui("Snapshot history")}</h3>
          <span class="count-badge">{log.length}{hasOlder ? "+" : ""}</span>
        </div>
        <span class="block-hint">{$ui("Newest first")}</span>
      </div>
      {#if log.length === 0}
        <p class="settings-empty">{loading ? $ui("Loading history…") : $ui("No snapshots yet.")}</p>
      {:else}
        <input
          class="control-field history-search"
          type="search"
          aria-label={$ui("Filter loaded snapshots")}
          placeholder={$ui("Filter loaded snapshots by title, author or date")}
          bind:value={historyQuery} />
        <ul class="git-log-list">
          {#each visibleLog as entry (entry.hash)}
            <li class:expanded={expandedHistoryHash === entry.hash}>
              <button
                type="button"
                class="git-history-toggle"
                aria-expanded={expandedHistoryHash === entry.hash}
                onclick={() => void toggleHistoryMessage(entry.hash)}>
                <span class="git-disclosure-chevron" aria-hidden="true">
                  {#if expandedHistoryHash === entry.hash}<ChevronDown
                      size={16}
                      strokeWidth={1.8} />{:else}<ChevronRight size={16} strokeWidth={1.8} />{/if}
                </span>
                <span class="git-history-copy">
                  <strong>{entry.subject || $ui("Untitled snapshot")}</strong>
                  <small
                    >{entry.hash === log[0]?.hash ? `${$ui("Latest")} · ` : ""}{snapshotDateLabel(
                      entry.date,
                      $displayLanguage,
                    )} · {entry.author}{inspected[entry.hash]?.issues.length
                      ? ` · ${$ui("Check dependencies")}`
                      : ""}</small>
                </span>
              </button>
              {#if expandedHistoryHash === entry.hash}
                <div class="git-history-details">
                  {#if historyMessageLoading === entry.hash}
                    <p>{$ui("Loading message…")}</p>
                  {:else}
                    {@const historyBody = snapshotMessageBody(historyMessages[entry.hash] ?? "")}
                    <p class:empty={!historyBody}>{historyBody || $ui("No additional notes for this snapshot.")}</p>
                  {/if}
                  <details class="git-technical-details">
                    <summary>{$ui("Technical details")}</summary>
                    <code>{entry.hash}</code>
                    {#each entry.parents as parent}<code>{$ui("Parent · {0}", parent)}</code>{/each}
                  </details>
                  {#if inspecting === entry.hash}
                    <p role="status">{$ui("Checking snapshot files…")}</p>
                  {:else if inspected[entry.hash]?.issues.length}
                    {@const check = inspected[entry.hash]}
                    <div class="git-diagnostics" role="status">
                      <strong
                        >{check.failed
                          ? $ui("Project preview unavailable")
                          : $ui("Incomplete snapshot · missing links")}</strong>
                      <ul>
                        {#each check.issues as issue}<li>{$nativeErrorText(issue)}</li>{/each}
                      </ul>
                      {#if check.failed}{$ui(
                          "Use Review changes to inspect individual files. Collapse and reopen to retry.",
                        )}{/if}
                    </div>
                  {/if}
                  {#if unavailable.includes(entry.hash)}
                    <p role="status">{$ui("Project preview unavailable. Review the changed files for details.")}</p>
                  {/if}
                  <div class="git-history-actions">
                    <button
                      class="primary-button"
                      disabled={busy ||
                        inspecting === entry.hash ||
                        !inspected[entry.hash] ||
                        inspected[entry.hash].failed}
                      onclick={(event) => {
                        returnFocus = event.currentTarget;
                        unavailable = unavailable.filter((hash) => hash !== entry.hash);
                        reader = entry;
                      }}>{$ui("Open read-only")}</button>
                    <button
                      type="button"
                      class="quiet-button"
                      disabled={busy}
                      onclick={(event) => {
                        returnFocus = event.currentTarget;
                        void selectCommit(entry.hash);
                      }}>{$ui("Review changes")}</button>
                    <button type="button" class="danger-button" disabled={blocked} onclick={() => askReset(entry.hash)}
                      >{$ui("Restore this snapshot…")}</button>
                  </div>
                </div>
              {/if}
            </li>
          {/each}
        </ul>
        {#if !visibleLog.length}<p class="settings-empty">{$ui("No matching snapshots in the loaded history.")}</p>{/if}
        {#if hasOlder}
          <button class="quiet-button" disabled={loading || loadingOlder} onclick={() => void olderHistory()}
            >{loadingOlder ? $ui("Loading…") : $ui("Load older snapshots")}</button>
        {/if}
      {/if}
      {#if reader}
        {@const entry = reader}
        <SnapshotReader
          {projectId}
          {entry}
          close={() => {
            reader = null;
            void restoreHistoryFocus();
          }}
          unavailable={() => {
            if (!unavailable.includes(entry.hash)) unavailable = [...unavailable, entry.hash];
          }} />
      {/if}
      {#if selectedCommit}
        {@const snapshotEntry = log.find((entry) => entry.hash === selectedCommit)}
        <div class="modal-backdrop">
          <div
            bind:this={snapshotDialog}
            class="dialog git-snapshot-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="snapshot-title"
            tabindex="-1"
            onkeydown={(event) => trapModalFocus(event, snapshotDialog)}>
            <div class="new-form-heading">
              <div>
                <span class="panel-kicker">{$ui("SNAPSHOT DETAILS")}</span>
                <strong id="snapshot-title">{snapshotEntry?.subject ?? $ui("Snapshot details")}</strong>
                <small class="git-snapshot-meta"
                  >{snapshotEntry
                    ? `${snapshotDateLabel(snapshotEntry.date, $displayLanguage)} · ${snapshotEntry.author}`
                    : $ui("Snapshot")}</small>
                {#if selectedCommitMessage}
                  {@const messageBody = snapshotMessageBody(selectedCommitMessage)}
                  {#if messageBody}
                    <p class="git-snapshot-comment">{messageBody}</p>
                  {/if}
                {/if}
                <details class="git-technical-details snapshot-technical-details">
                  <summary>{$ui("Technical details")}</summary>
                  <code>{selectedCommit}</code>
                </details>
              </div>
              <button
                type="button"
                id="git-snapshot-close"
                class="new-form-close"
                aria-label={$ui("Close snapshot details")}
                onclick={closeSnapshotModal}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
            </div>
            <div class="git-snapshot-summary">
              <div>
                <strong
                  >{$ui(
                    snapshotChanges.length === 1 ? "{0} changed file" : "{0} changed files",
                    snapshotChanges.length,
                  )}</strong>
                <span
                  >{snapshotEntry?.parents.length
                    ? $ui("Compared with the first parent")
                    : $ui("First snapshot")}</span>
              </div>
              <button type="button" class="danger-button" disabled={blocked} onclick={() => askReset(selectedCommit!)}
                >{$ui("Restore this snapshot…")}</button>
            </div>
            {#if snapshotChanges.length === 0}
              <p class="settings-empty">
                {busy
                  ? $ui("Loading changes…")
                  : (snapshotEntry?.parents.length ?? 0) > 1
                    ? $ui("This merge records both histories. The project files match the first parent.")
                    : $ui("No project file changes in this snapshot.")}
              </p>
            {:else}
              <div class="git-snapshot-layout">
                <div class="git-snapshot-files">
                  {#each snapshotChangeGroups as group}
                    <section
                      class:change-added={group.kind === "added"}
                      class:change-modified={group.kind === "modified"}
                      class:change-deleted={group.kind === "deleted"}
                      class="git-change-category">
                      <button
                        type="button"
                        class="git-change-category-toggle"
                        onclick={() => toggleSnapshotGroup(group.id)}>
                        <span class="git-tree-chevron" aria-hidden="true"
                          >{#if snapshotGroupExpanded(group.id)}<ChevronDown
                              size={14}
                              strokeWidth={1.8}
                              aria-hidden="true" />{:else}<ChevronRight
                              size={14}
                              strokeWidth={1.8}
                              aria-hidden="true" />{/if}</span>
                        <span class="git-change-kind">{group.kind === "other" ? $ui("Changes") : $ui(group.kind)}</span>
                        <span>{group.label}</span>
                        <small>{group.changes.length}</small>
                      </button>
                      {#if snapshotGroupExpanded(group.id)}<ul class="git-path-list compact">
                          {#each group.changes as change (change.path)}
                            <li>
                              <button
                                type="button"
                                class:active={selectedChangePath === change.path}
                                class="git-file-button"
                                onclick={() => void selectSnapshotChange(change.path)}
                                ><span
                                  class:change-added={changeStatus(change.status) === "A"}
                                  class:change-deleted={changeStatus(change.status) === "D"}
                                  class="git-change-status">{changeStatus(change.status)}</span
                                ><span>{snapshotChangeLabel(change.path)}</span></button>
                            </li>
                          {/each}
                        </ul>{/if}
                    </section>
                  {/each}
                </div>
                <div class="git-diff-panel">
                  {#if diffLoading}
                    <p class="settings-empty">{$ui("Loading diff…")}</p>
                  {:else if selectedChangePath}
                    <div class="git-diff-heading">
                      <div class="git-diff-file-copy">
                        <strong>{snapshotChangeLabel(selectedChangePath)}</strong>
                        <details class="git-technical-details">
                          <summary>{$ui("Show stored path")}</summary>
                          <code>{selectedChangePath}</code>
                        </details>
                      </div>
                      <label class="diff-wrap-toggle">
                        <input class="choice-input" type="checkbox" bind:checked={wrapDiffLines} />
                        <span>{$ui("Wrap lines")}</span>
                      </label>
                    </div>
                    {#if changeDiff}
                      <pre class:diff-wrap={wrapDiffLines} class="git-diff-view">{#each diffLines as line}<span
                            class={diffLineClass(line)}
                            >{line}
</span>{/each}</pre>
                    {:else}
                      <p class="settings-empty">{$ui("No textual diff available for this file.")}</p>
                    {/if}
                  {:else}
                    <p class="settings-empty">{$ui("Choose a changed file to view its diff.")}</p>
                  {/if}
                </div>
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </section>

    <section class="git-block git-repository-block elevated">
      <button
        type="button"
        class="git-section-toggle"
        aria-expanded={repositoryExpanded}
        onclick={() => (repositoryExpanded = !repositoryExpanded)}>
        <span class="heading-left">
          <span class="heading-icon"><Cable size={14} strokeWidth={1.8} aria-hidden="true" /></span>
          <span>
            <strong>{$ui("Backup & repository")}</strong>
            <small
              >{remotes.length === 1 ? $ui("{0} remote", 1) : $ui("{0} remotes", remotes.length)} · {tool?.version}</small>
          </span>
        </span>
        <span class="git-disclosure-chevron" aria-hidden="true">
          {#if repositoryExpanded}<ChevronDown size={16} strokeWidth={1.8} />{:else}<ChevronRight
              size={16}
              strokeWidth={1.8} />{/if}
        </span>
      </button>
      {#if repositoryExpanded}
        <div class="git-repository-content">
          <div class="git-repository-group">
            <div class="git-subsection-heading">
              <div>
                <strong>{$ui("Backup destinations")}</strong>
                <small
                  >{$ui(
                    "Connect an existing Git repository. Automatic backup is optional and applies to this device.",
                  )}</small>
              </div>
              <button type="button" class="primary-button" disabled={busy} onclick={openAddRemoteModal}
                >{$ui("Connect repository")}</button>
            </div>
            {#if $backupView.root === projectId && (automatic || backups?.notice || $backupView.error)}
              {@const summary = backupSummary($backupView, log[0]?.hash)}
              <div class="transfer-review" role="status">
                <strong>{summary.label}</strong>
                <span>{summary.detail}</span>
                {#if automatic}
                  <span
                    >{$ui("Back up after each snapshot")} · {automatic.target.remote.name} · {automatic.target
                      .branch}</span>
                  {#if automatic.error}<span>{$ui("Use Back up now to review and retry.")}</span>{/if}
                  <button
                    type="button"
                    class="quiet-button"
                    disabled={busy}
                    onclick={() =>
                      void withBusy($ui("Stopping automatic backup…"), () => setAutomaticBackup(projectId, null))}
                    >{$ui("Turn off automatic backup")}</button>
                {/if}
              </div>
            {/if}
            <p class="destination-note">
              {$ui(
                "We recommend a private repository. Public history can expose deleted text, attachments and author details. Daena cannot verify repository visibility.",
              )}
            </p>
            {#if !status.branch}<p class="destination-note">
                {$ui("Switch to a local branch in Git before checking or pushing.")}
              </p>{/if}
            {#if remotes.length === 0}
              <p class="settings-empty">{$ui("No remotes configured. Local snapshots still work without one.")}</p>
            {:else}
              <ul class="git-remote-list">
                {#each remotes as remote}
                  {@const receipt = backups?.receipts.find(
                    (item) =>
                      item.remote.name === remote.name &&
                      item.remote.pushUrl === remote.pushUrl &&
                      item.remote.fetchUrl === remote.fetchUrl &&
                      item.branch === status?.branch,
                  )}
                  {@const needsReview = !!log.length && receipt?.hash !== log[0].hash}
                  <li>
                    <div>
                      <strong>{remote.name} · {status.branch || $ui("Detached HEAD")}</strong>
                      <small>{$ui("Visibility unknown")}</small>
                      {#if remote.pushUrl}<small>{$ui("Push")} · <bdi>{remote.pushUrl}</bdi></small>{/if}
                      {#if remote.fetchUrl && remote.pushUrl !== remote.fetchUrl}<small
                          >{$ui("Fetch")} · <bdi>{remote.fetchUrl}</bdi></small
                        >{/if}
                      {#if remote.blockedReason}<p class="git-diagnostics">
                          {$nativeErrorText(remote.blockedReason)}
                        </p>{/if}
                      {#if receipt}
                        <p role="status" class="destination-note">
                          {$ui("Last confirmed backup")} · <code title={receipt.hash}>{receipt.hash.slice(0, 10)}</code>
                          · {new Date(receipt.confirmedAt).toLocaleString($displayLanguage)}
                          {#if receipt.hash !== log[0]?.hash}
                            {$ui("The latest snapshot is different.")}{:else if automatic?.error || backups?.notice}
                            {$ui("Current remote state unconfirmed.")}{:else}
                            {$ui("The branch matched at that check.")}{/if}
                          {#if totalChangeCount}
                            {$ui("Changes since the latest snapshot stay on this device.")}{/if}
                        </p>
                      {/if}
                      {#if !automatic && backups && status.branch && !remote.blockedReason}
                        <label class="auto-backup">
                          <input
                            class="choice-input"
                            type="checkbox"
                            checked={false}
                            disabled={busy || loading || needsReview}
                            onclick={(event) => {
                              event.preventDefault();
                              reviewDestination(remote, "enable");
                            }} />
                          {$ui("Back up after each snapshot")}
                        </label>
                        {#if needsReview}<small
                            >{$ui(
                              "Use Back up now to confirm existing history before enabling automatic backup.",
                            )}</small
                          >{/if}
                      {/if}
                      {#if destinationResult?.name === remote.name}
                        <p role="status" class:git-diagnostics={destinationResult.failed} class="destination-note">
                          {destinationResult.failed
                            ? $nativeErrorText(destinationResult.message)
                            : destinationResult.message}
                        </p>
                      {/if}
                    </div>
                    <div class="git-remote-actions">
                      <button
                        type="button"
                        class="quiet-button"
                        disabled={backupBusy || busy || loading || !status.branch || Boolean(remote.blockedReason)}
                        onclick={() => reviewDestination(remote, "check")}>{$ui("Check destination…")}</button>
                      <button
                        type="button"
                        class="primary-button compact-button"
                        disabled={backupBusy ||
                          blocked ||
                          !status.branch ||
                          log.length === 0 ||
                          Boolean(remote.blockedReason)}
                        title={!status.branch
                          ? $ui("Switch to a branch before backing up")
                          : log.length === 0
                            ? $ui("Create a snapshot before backing up")
                            : $ui("Verify and back up the latest snapshot")}
                        onclick={() => reviewDestination(remote, "backup")}>{$ui("Back up now…")}</button>
                      <button
                        type="button"
                        class="quiet-button"
                        disabled={backupBusy ||
                          blocked ||
                          !status.branch ||
                          log.length === 0 ||
                          Boolean(remote.blockedReason)}
                        title={!status.branch
                          ? $ui("Switch to a branch before pushing")
                          : log.length === 0
                            ? $ui("Create a snapshot before pushing")
                            : $ui("Push {0} to {1}", status.branch, remote.name)}
                        onclick={() => reviewDestination(remote, "push")}>{$ui("Push…")}</button>
                      <button
                        type="button"
                        class="quiet-button"
                        disabled={busy}
                        onclick={() => openEditRemoteModal(remote)}>{$ui("Edit URL")}</button>
                      <button
                        type="button"
                        class="quiet-button"
                        disabled={busy}
                        onclick={() => void removeRemote(remote.name)}>{$ui("Remove")}</button>
                    </div>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
          <div class="git-repository-group">
            <div class="git-subsection-heading">
              <div>
                <strong>{$ui("History maintenance")}</strong>
                <small>{$ui("Git: {0}. Condensing permanently removes earlier local snapshots.", tool?.version)}</small>
              </div>
              {#if log.length > 1}
                <button
                  type="button"
                  class="quiet-button"
                  disabled={busy || !preflight?.ready || preflight.staging_paths.length > 0}
                  title={preflight?.staging_paths.length
                    ? $ui("Create a snapshot for pending changes first")
                    : $ui("Replace history with one snapshot of the latest committed state")}
                  onclick={askSuperSquash}>{$ui("Condense history…")}</button>
              {/if}
            </div>
          </div>
        </div>
      {/if}
    </section>
  {/if}
</div>

{#if remoteModalOpen}
  <div class="modal-backdrop">
    <div
      bind:this={remoteDialog}
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="git-remote-title"
      tabindex="-1"
      onkeydown={(event) => trapModalFocus(event, remoteDialog)}>
      <div class="new-form-heading">
        <div>
          <span class="panel-kicker">{$ui("BACKUP DESTINATION")}</span>
          <strong id="git-remote-title"
            >{remoteModalMode === "add" ? $ui("Connect repository") : $ui("Edit {0}", editingRemoteName)}</strong>
        </div>
        <button type="button" class="new-form-close" aria-label={$ui("Close remote dialog")} onclick={closeRemoteModal}
          ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </div>
      <form onsubmit={(event) => (event.preventDefault(), void submitRemoteModal())}>
        <div class="git-remote-form">
          {#if remoteModalMode === "add"}
            <label class="create-input-field" for="git-remote-name">
              <span>{$ui("Name")}</span>
              <input
                class="control-field"
                id="git-remote-name"
                bind:value={remoteName}
                placeholder={remotes.length === 0 ? $ui("origin") : $ui("upstream")} />
            </label>
          {:else}
            <p class="dialog-body-copy">
              {$ui("Update the repository URL for")} <code>{editingRemoteName}</code>.
              {#if remotes.find((item) => item.name === editingRemoteName)?.separatePushUrl}
                {$ui("This changes only the fetch address. The explicit push address stays configured in Git.")}
              {/if}
            </p>
          {/if}
          <label class="create-input-field" for="git-remote-url">
            <span>{$ui("Repository URL")}</span>
            <input
              class="control-field"
              id="git-remote-url"
              type="text"
              inputmode="url"
              autocomplete="off"
              spellcheck="false"
              bind:value={remoteUrl}
              placeholder={$ui("https://example.com/author/project.git")} />
          </label>
          {#if remoteError}<p class="git-diagnostics" role="alert">{$nativeErrorText(remoteError)}</p>{/if}
          <p class="destination-note">
            {$ui(
              "Use an existing repository. Keep passwords and tokens out of the URL. Daena uses system Git for sign-in. Saving this address contacts no server.",
            )}
          </p>
        </div>
        <div class="new-form-actions">
          <button type="button" class="quiet-button" onclick={closeRemoteModal}>{$ui("Cancel")}</button>
          <button
            type="submit"
            class="primary-button"
            disabled={busy || !remoteUrl.trim() || (remoteModalMode === "add" && !remoteName.trim())}
            >{remoteModalMode === "add" ? $ui("Save destination") : $ui("Save URL")}</button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if confirmation}
  <div class="modal-backdrop">
    <div
      bind:this={confirmationDialog}
      class="dialog"
      role="alertdialog"
      aria-modal="true"
      aria-labelledby="git-confirm-title"
      aria-describedby="git-confirm-description"
      tabindex="-1"
      onkeydown={(event) => trapModalFocus(event, confirmationDialog)}>
      <div class="new-form-heading">
        <div>
          <span class="panel-kicker">{$ui("CONFIRM SNAPSHOT ACTION")}</span>
          <strong id="git-confirm-title">{confirmation.title}</strong>
        </div>
        <button
          type="button"
          class="new-form-close"
          aria-label={$ui("Close confirmation")}
          disabled={confirmationBusy}
          onclick={closeConfirmation}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
      </div>
      <p id="git-confirm-description" class="dialog-body-copy" role="status">
        {remoteRequest?.action === "backup"
          ? remoteRequest.stopping
            ? $ui("Stopping backup…")
            : $ui(
                "Checking files, backing up and verifying the remote branch… Complete any sign-in requested by system Git.",
              )
          : remoteRequest
            ? remoteRequest.stopping
              ? $ui("Cancelling check…")
              : $ui(
                  "Checking destination… Complete any sign-in requested by system Git. This check stops after one minute.",
                )
            : confirmation.message}
      </p>
      {#if confirmation.transfer}
        {@const transfer = confirmation.transfer}
        {@const destination = transfer.destination}
        <div class="transfer-review">
          <strong>{destination.remote.name} · {destination.recovery?.branch ?? destination.branch}</strong>
          <span>{$ui("Push")} · <bdi>{destination.remote.pushUrl}</bdi></span>
          {#if destination.remote.fetchUrl !== destination.remote.pushUrl}
            <span>{$ui("Fetch")} · <bdi>{destination.remote.fetchUrl}</bdi></span>
          {/if}
          {#if destination.recovery && destination.recovery.branch !== destination.branch}
            <span>{$ui("Local branch")} · {destination.branch}</span>
          {/if}
          {#if pushHead}
            <span
              >{$ui("Latest local snapshot")} · {log[0]?.subject || $ui("Untitled snapshot")} ({destination.head?.slice(
                0,
                10,
              )})</span>
            {#if pushHead && !pushInspection}
              <span role="status">{$ui("Checking local snapshot files…")}</span>
            {:else if pushInspection?.issues.length}
              <span class="git-diagnostics" role="status">
                <strong
                  >{pushInspection.failed ? $ui("Project preview unavailable.") : $ui("Incomplete snapshot.")}</strong>
                {$nativeErrorText(pushInspection.issues[0])}
                {transfer.action === "backup"
                  ? $ui(
                      "Review this snapshot in History. Create a complete follow-up snapshot or retry if the preview was unavailable.",
                    )
                  : $ui("This snapshot may not open on another device. Review it in History before pushing.")}
              </span>
            {/if}
          {/if}
          {#if pushHead || transfer.action === "enable"}
            <span
              >{$ui(
                "Visibility unknown. Public history can expose deleted text, attachments and author details. Check that this repository is private before sending private work.",
              )}</span>
          {/if}
        </div>
      {/if}
      {#if confirmation.squash}
        <label class="create-input-field squash-message-field" for="squash-message">
          <span>{$ui("Snapshot message")} <small>{$ui("(optional)")}</small></span>
          <input
            class="control-field"
            id="squash-message"
            bind:value={squashMessage}
            placeholder={$ui("Consolidate snapshot history")} />
        </label>
      {/if}
      <div class="new-form-actions">
        <button
          id="git-confirm-cancel"
          type="button"
          class="quiet-button"
          disabled={remoteRequest ? remoteRequest.stopping : confirmationBusy}
          onclick={() => (remoteRequest ? cancelRemoteRequest() : closeConfirmation())}
          >{remoteRequest?.action === "backup"
            ? $ui("Stop backup")
            : remoteRequest
              ? $ui("Cancel check")
              : $ui("Cancel")}</button>
        <button
          type="button"
          class="primary-button"
          class:danger-button={!confirmation.transfer ||
            confirmation.transfer.action === "rewrite" ||
            confirmation.transfer.action === "restore"}
          disabled={busy ||
            confirmationBusy ||
            Boolean(pushHead && !pushInspection) ||
            Boolean(confirmation.transfer?.action === "backup" && pushInspection?.issues.length)}
          onclick={() => void runConfirmation()}>{confirmation.confirmLabel}</button>
      </div>
    </div>
  </div>
{/if}

<style>
.signing-error {
  color: var(--danger);
  overflow-wrap: anywhere;
}
.snapshot-result {
  color: var(--theme-success-text, #3f8b4d);
  font-size: 13px;
  margin: 0;
  overflow-wrap: anywhere;
}
.file-review {
  margin: 6px 0 0 24px;
  font-size: 12px;
  color: var(--ink-soft);
  min-width: 0;
}
.file-review summary {
  cursor: pointer;
}
.inspect {
  width: 100%;
  display: grid;
  gap: 3px;
  border: 0;
  padding: 9px 0;
  text-align: left;
  color: var(--accent-dark);
  font-size: 12px;
  background: none;
  cursor: pointer;
  overflow-wrap: anywhere;
}
.inspect code {
  color: var(--ink-soft);
  font-size: 11px;
  white-space: normal;
}
.working-preview {
  max-height: 240px;
  overflow: auto;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  padding: 10px;
  background: var(--surface);
  color: var(--ink);
  border-radius: 7px;
}
.history-search {
  padding: 10px 12px;
  font-size: 13px;
}
.git-history-actions .danger-button {
  margin-inline-start: auto;
}
.git-history-details,
.git-section-copy {
  min-width: 0;
  overflow-wrap: anywhere;
}
.git-log-list li.expanded .git-history-copy strong {
  white-space: normal;
  overflow-wrap: anywhere;
}
.merge-paths {
  margin: 0;
  max-height: 30vh;
  overflow: auto;
  overflow-wrap: anywhere;
  font-size: 12px;
}
.git-settings {
  grid-template-columns: minmax(0, 1fr);
  display: grid;
  gap: 16px;
}
.git-overview,
.git-block {
  display: grid;
  gap: 12px;
  padding: 17px 18px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
.git-overview {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 18px;
}
.git-overview strong,
.git-overview small {
  display: block;
}
.git-overview > div:first-child strong {
  font-size: 15px;
}
.git-overview small {
  margin-top: 4px;
  color: var(--ink-soft);
  font-size: 11px;
}
.git-overview-stat {
  min-width: 92px;
  padding-left: 18px;
  border-left: 1px solid var(--line);
}
.git-overview-stat strong {
  color: var(--accent-dark);
  font-size: 19px;
}
.git-overview-stat.git-overview-warn strong {
  color: var(--accent);
}
.git-section-copy {
  margin: -4px 0 13px;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.45;
}
.git-block h3 {
  margin: 0 0 10px;
  font-size: 14px;
}
.git-block-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 10px;
}

.git-tool-ok {
  margin: 0 0 10px;
  color: var(--ink-soft);
  font-size: 12px;
}
.git-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 12px;
}
.git-change-toolbar {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}
.git-change-toolbar small {
  display: block;
}
.git-change-toolbar small {
  margin-top: 3px;
  color: var(--ink-soft);
  font-size: 11px;
}
.git-change-toolbar .git-actions {
  margin: 0;
}
.git-commit-card {
  display: grid;
  gap: 12px;
  padding: 12px;
  border: 1px solid var(--theme-warning-border, #e5d8c6);
  border-radius: 10px;
  background: var(--theme-warning-bg, #fcf8f1);
}
.git-disclosure {
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
}
.git-disclosure-toggle,
.git-message-toggle,
.git-section-toggle,
.git-history-toggle {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 12px;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  text-align: left;
  cursor: pointer;
}
.git-disclosure-toggle:hover,
.git-message-toggle:hover,
.git-section-toggle:hover,
.git-history-toggle:hover {
  background: color-mix(in srgb, var(--surface-muted) 70%, transparent);
}
.git-disclosure-copy,
.git-history-copy {
  min-width: 0;
  display: grid;
  gap: 3px;
}
.git-disclosure-copy > span {
  color: var(--ink-faint);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.git-disclosure-copy strong,
.git-history-copy strong {
  min-width: 0;
  overflow: hidden;
  color: var(--ink);
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.git-disclosure-copy small,
.git-history-copy small {
  color: var(--ink-soft);
  font-size: 11px;
}
.git-disclosure-chevron {
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  color: var(--ink-faint);
}
.git-disclosure-body {
  padding: 12px 12px 0;
  border-top: 1px solid var(--line);
}
.git-message-toggle {
  padding: 2px 2px 10px;
  border-bottom: 1px solid var(--theme-warning-border, #e5d8c6);
}
.git-message-toggle[aria-expanded="false"] {
  padding-bottom: 2px;
  border-bottom: 0;
}
.git-message-actions,
.git-commit-footer,
.git-history-actions,
.git-subsection-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
}
.git-message-actions {
  justify-content: flex-start;
}
.git-commit-footer {
  padding-top: 10px;
  border-top: 1px solid var(--theme-warning-border, #e5d8c6);
}
.git-commit-footer > span {
  color: var(--theme-danger-text, #9b4438);
  font-size: 11px;
}
.git-commit-footer > span.ready {
  color: var(--theme-success-text, #3f7449);
}
.git-remote-list,
.git-path-list,
.git-log-list,
.git-change-list {
  list-style: none;
  margin: 0 0 14px;
  padding: 0;
  display: grid;
  gap: 8px;
}
.auto-backup {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  font-size: 13px;
}
.destination-note {
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
  margin: 6px 0 12px;
  overflow-wrap: anywhere;
}
.transfer-review {
  display: grid;
  gap: 6px;
  padding: 12px;
  background: var(--canvas);
  border-radius: 8px;
  font-size: 13px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.git-remote-list li {
  display: flex;
  flex-wrap: wrap;
  overflow-wrap: anywhere;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.git-remote-list strong,
.git-remote-list small,
.git-change-list strong,
.git-change-list small {
  display: block;
}
.git-remote-list small,
.git-change-list small {
  margin-top: 3px;
  color: var(--ink-soft);
  font-size: 11px;
}
.git-remote-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.compact-button {
  padding: 7px 10px;
}
.inline-warning {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 11px 13px;
  border: 1px solid var(--theme-danger-border, #e5c4b4);
  border-radius: 9px;
  background: var(--theme-danger-bg, #fff4ee);
  color: var(--theme-danger-text, #7a4a36);
  font-size: 12px;
}
.inline-retry {
  display: block;
  margin-top: 10px;
}
.load-error {
  border-color: var(--theme-danger-border, #e5c4b4);
  background: var(--theme-danger-bg, #fff4ee);
}
.selection-note {
  font-size: 13px;
  overflow-wrap: anywhere;
}
.selection-note strong,
.selection-note label {
  display: block;
  margin-block: 6px;
}
.git-diagnostics {
  padding: 11px 13px;
  border: 1px solid var(--theme-danger-border, #e5c4b4);
  border-radius: 9px;
  background: var(--theme-danger-bg, #fff4ee);
  color: var(--theme-danger-text, #7a4a36);
  font-size: 12px;
}
.git-diagnostics strong {
  display: block;
  margin-bottom: 5px;
}
.git-diagnostics ul {
  margin: 0;
  padding-left: 18px;
}
.git-diagnostics li + li {
  margin-top: 3px;
}
.git-remote-form {
  display: grid;
  gap: 10px;
  margin-bottom: 14px;
}
.git-change-list label {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  font-size: 12px;
}
.git-change-list li {
  padding: 9px 10px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: var(--canvas);
}
.git-change-list li.selected {
  border-color: var(--theme-warning-border, #d8c3a5);
  background: var(--theme-warning-bg, #fffaf2);
}
.git-change-list strong {
  font-size: 13px;
}
.git-path-list.compact {
  max-height: 220px;
  overflow: auto;
}
.git-file-button {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 9px;
  border: 0;
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: inherit;
  font-size: 12px;
  line-height: 1.35;
  padding: 8px 0;
}
.git-change-status {
  flex: 0 0 22px;
  color: var(--accent);
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  font-size: 10px;
  font-weight: 800;
  text-align: center;
}
.git-change-status.change-added {
  color: var(--theme-success-text, #3f8b4d);
}
.git-change-status.change-deleted {
  color: var(--theme-danger-text, #a44d42);
}
.git-file-button.active {
  color: var(--accent-dark);
}
.git-log-list {
  margin-bottom: 0;
}
.git-log-list li {
  display: grid;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
}
.git-log-list li.expanded {
  border-color: var(--theme-warning-border, #d8c3a5);
  background: var(--surface-muted);
}
.git-history-toggle {
  justify-content: flex-start;
}
.git-history-copy {
  flex: 1;
}
.git-history-details {
  display: grid;
  gap: 10px;
  padding: 0 12px 12px 40px;
  border-top: 1px solid var(--line);
}
.git-history-details > p {
  max-width: 78ch;
  margin: 10px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
}
.git-history-details > p.empty {
  color: var(--ink-faint);
  font-style: italic;
}
.git-history-actions {
  justify-content: flex-start;
}
.git-technical-details {
  min-width: 0;
  color: var(--ink-faint);
  font-size: 10px;
}
.git-technical-details summary {
  width: fit-content;
  cursor: pointer;
  font-weight: 700;
}
.git-technical-details code {
  display: block;
  margin-top: 6px;
  color: var(--ink-soft);
  font-size: 10px;
  overflow-wrap: anywhere;
  white-space: normal;
}
.snapshot-technical-details {
  margin-top: 8px;
}
.git-repository-block {
  gap: 0;
  overflow: hidden;
  padding: 0;
}
.git-section-toggle {
  padding: 15px 17px;
}
.git-section-toggle .heading-left {
  min-width: 0;
}
.git-section-toggle .heading-left > span:last-child {
  min-width: 0;
  display: grid;
  gap: 3px;
}
.git-section-toggle strong {
  font-size: 14px;
}
.git-section-toggle small,
.git-subsection-heading small {
  color: var(--ink-soft);
  font-size: 11px;
}
.git-repository-content {
  display: grid;
  border-top: 1px solid var(--line);
}
.git-repository-group {
  padding: 15px 17px;
}
.git-repository-group + .git-repository-group {
  border-top: 1px solid var(--line);
}
.git-subsection-heading {
  margin-bottom: 12px;
}
.git-subsection-heading strong,
.git-subsection-heading small {
  display: block;
}
.git-subsection-heading small {
  margin-top: 3px;
}
.git-repository-group .git-remote-list {
  margin-bottom: 0;
}
.dialog.git-snapshot-dialog {
  width: calc(100vw - 64px);
  max-width: 1400px;
  min-width: 0;
  overflow-wrap: anywhere;
  max-height: calc(100vh - 48px);
  overflow: auto;
}
.git-snapshot-dialog .new-form-heading > div {
  min-width: 0;
}
.git-snapshot-meta {
  display: block;
  min-width: 0;
  overflow-wrap: anywhere;
  margin-top: 4px;
  color: var(--ink-soft);
  font-size: 11px;
}
.git-snapshot-comment {
  margin: 12px 0 0;
  max-width: 78ch;
  color: var(--ink-soft);
  white-space: pre-wrap;
  line-height: 1.55;
}
.git-snapshot-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 14px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--line);
}
.git-snapshot-summary > div {
  display: grid;
  gap: 3px;
}
.git-snapshot-summary span {
  color: var(--ink-soft);
  font-size: 11px;
}
.git-snapshot-layout {
  display: grid;
  grid-template-columns: minmax(280px, 0.72fr) minmax(0, 1.8fr);
  gap: 16px;
}
.git-snapshot-files {
  min-width: 0;
  max-height: 460px;
  overflow: auto;
}
.git-change-category + .git-change-category {
  margin-top: 15px;
}
.git-change-category-toggle {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 6px;
  padding: 7px 9px;
  border-top: 0;
  border-right: 0;
  border-bottom: 0;
  border-left: 3px solid var(--line);
  border-radius: 5px;
  background: var(--canvas);
  color: var(--ink-soft);
  font-size: 11px;
  font-family: inherit;
  font-weight: 800;
  letter-spacing: 0.04em;
  text-align: left;
  cursor: pointer;
}
.git-change-category.change-added .git-change-category-toggle {
  border-left-color: var(--theme-success-border, #5b9b68);
  background: var(--theme-success-bg, #edf7ec);
  color: var(--theme-success-text, #3f7449);
}
.git-change-category.change-modified .git-change-category-toggle {
  border-left-color: var(--theme-warning-border, #c9973e);
  background: var(--theme-warning-bg, #fff7e5);
  color: var(--theme-warning-text, #946c24);
}
.git-change-category.change-deleted .git-change-category-toggle {
  border-left-color: var(--theme-danger-border, #b85b4e);
  background: var(--theme-danger-bg, #fbecea);
  color: var(--theme-danger-text, #98443a);
}
.git-change-kind {
  flex: 0 0 auto;
  font-size: 9px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.git-tree-chevron {
  flex: 0 0 10px;
  font-size: 14px;
  line-height: 1;
}
.git-change-category-toggle > span:nth-last-of-type(1) {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.git-change-category-toggle small {
  margin-left: auto;
  color: inherit;
  font-size: 10px;
}
.git-change-category .git-path-list {
  margin-bottom: 0;
}
.git-diff-panel {
  min-width: 0;
  min-height: 240px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
}
.git-diff-heading {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 9px;
  font-size: 11px;
}
.git-diff-heading strong {
  min-width: 0;
  overflow-wrap: anywhere;
}
.git-diff-file-copy {
  min-width: 0;
  display: grid;
  gap: 4px;
}
.diff-wrap-toggle {
  flex: 0 0 auto;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--ink-soft);
  font-size: 10px;
}
.diff-wrap-toggle input {
  width: 14px;
  height: 14px;
}
.git-file-preview {
  margin: 0;
  max-height: 420px;
  overflow: auto;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--theme-warning-bg, #f7f4ee);
  font-size: 11px;
  white-space: pre-wrap;
}
.git-diff-view {
  max-height: 420px;
  margin: 0;
  overflow: auto;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
  color: var(--ink);
  font:
    11px/1.55 ui-monospace,
    SFMono-Regular,
    Menlo,
    monospace;
  white-space: pre;
}
.git-diff-view.diff-wrap {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.git-diff-view span {
  display: block;
  width: max-content;
  min-width: 100%;
  min-height: 1.55em;
  padding: 0 10px;
}
.git-diff-view.diff-wrap span {
  width: auto;
}
.git-diff-view .diff-added {
  background: var(--theme-success-bg, #e7f3e5);
  color: var(--theme-success-text, #2f6b3b);
}
.git-diff-view .diff-removed {
  background: var(--theme-danger-bg, #f7e5e1);
  color: var(--theme-danger-text, #9b4438);
}
.git-diff-view .diff-hunk {
  background: var(--theme-info-bg, #e8edf6);
  color: var(--theme-info-text, #4a638c);
}
.git-diff-view .diff-file-header {
  color: var(--ink-soft);
  font-weight: 700;
}
@media (max-width: 700px) {
  .git-overview {
    grid-template-columns: minmax(0, 1fr) auto;
  }
  .git-overview-stat {
    display: none;
  }
  .git-change-toolbar,
  .git-commit-footer,
  .git-subsection-heading,
  .git-remote-list li,
  .git-snapshot-summary,
  .git-diff-heading {
    align-items: stretch;
    flex-direction: column;
  }
  .git-change-toolbar .git-actions,
  .git-remote-actions {
    width: 100%;
  }
  .git-commit-footer .primary-button,
  .git-snapshot-summary .danger-button {
    width: 100%;
  }
  .git-history-details {
    padding-left: 12px;
  }
  .dialog.git-snapshot-dialog {
    width: calc(100vw - 24px);
    min-width: 0;
  }
  .git-snapshot-layout {
    grid-template-columns: 1fr;
  }
  .git-diff-panel {
    min-height: 180px;
  }
}
.git-recovery {
  padding: 14px;
  border: 1px solid var(--theme-danger-border, #e5c4b4);
  border-radius: 10px;
  background: var(--theme-danger-bg, #fff4ee);
}
.git-recovery p {
  margin: 8px 0 12px;
  color: var(--theme-danger-text, #7a4a36);
  font-size: 12px;
  line-height: 1.5;
}
.settings-empty {
  margin: 0 0 12px;
  color: var(--ink-soft);
  font-size: 13px;
}
.create-input-field {
  display: grid;
  gap: 6px;
  font-size: 12px;
}
.create-input-field > span {
  color: var(--ink-soft);
  font-size: 10px;
  font-weight: 700;
}
.create-input-field > .control-field {
  border-color: var(--line-strong);
  padding: 10px 11px;
  font-size: 12px;
}
.git-message-field {
  position: relative;
}
.git-message-field > textarea {
  line-height: 1.5;
  min-height: 104px;
}
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgb(30 28 22 / 45%);
}
.dialog {
  max-height: calc(100vh - 48px);
  overflow: auto;
  width: min(520px, 100%);
  padding: 18px;
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow-lg, 0 18px 40px rgb(40 40 20 / 18%));
}
.new-form-heading {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}
.new-form-close {
  border: 0;
  background: transparent;
  font-size: 20px;
  cursor: pointer;
}
.panel-kicker {
  display: block;
  margin-bottom: 4px;
  color: var(--ink-soft);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.14em;
}
.dialog-body-copy {
  margin: 0 0 12px;
  color: var(--ink-soft);
  font-size: 13px;
  line-height: 1.55;
}
.squash-message-field {
  margin: 16px 0 4px;
}
.squash-message-field > span small {
  color: var(--ink-faint);
  font-size: 10px;
  font-weight: 500;
}
.new-form-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
.plugin-warning {
  margin: 0 0 10px;
  color: var(--theme-danger-text, #a1482f);
  font-size: 12px;
}
@media (max-width: 620px) {
  .git-overview {
    grid-template-columns: 1fr auto;
  }
  .git-overview-stat {
    padding-left: 0;
    border-left: 0;
    text-align: right;
  }
  .git-overview > .quiet-button {
    grid-column: 1 / -1;
    justify-self: start;
  }
  .git-change-toolbar {
    align-items: stretch;
    flex-direction: column;
  }
  .git-change-toolbar .git-actions {
    margin-top: 2px;
  }
  .git-remote-list li,
  .git-log-list li {
    align-items: flex-start;
    flex-direction: column;
  }
}

.snapshot-setup {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 12px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
  font: var(--type-row);
}
.hero-stats {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 2px;
}
.stat-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 9px;
  border-radius: 999px;
  background: var(--surface-warm);
  border: 1px solid var(--line-soft);
  color: var(--ink-muted);
  font:
    600 11px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.block-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 16px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--theme-warning-border, #f0e8d9);
}
.heading-left {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}
.heading-icon {
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: var(--surface-warm);
  border: 1px solid var(--line-soft);
  color: var(--ink-muted);
}
.count-badge {
  display: inline-grid;
  place-items: center;
  min-width: 22px;
  height: 20px;
  padding: 0 7px;
  border-radius: 999px;
  background: var(--surface-warm);
  border: 1px solid var(--line-soft);
  color: var(--ink-muted);
  font:
    700 11px Inter,
    sans-serif;
}
.block-hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--ink-faint);
  font:
    500 11.5px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.empty-inline {
  display: flex;
  gap: 12px;
  align-items: flex-start;
  padding: 14px 14px;
  border: 1px dashed var(--line-strong);
  border-radius: 11px;
  background: var(--surface-quiet);
  color: var(--ink-muted);
}
.empty-inline strong {
  display: block;
  color: var(--ink);
  font:
    600 13px Inter,
    sans-serif;
  margin-bottom: 3px;
}
.empty-inline span {
  font:
    400 12px/1.5 Inter,
    sans-serif;
}
.git-block.elevated,
.git-overview.elevated,
.git-recovery.elevated {
  box-shadow:
    0 1px 0 rgba(48, 44, 38, 0.03),
    0 8px 24px rgba(48, 44, 38, 0.04);
}
</style>
