/**
 * Pure wire helpers for the isolated `daena.language` webview. The shell side
 * of this contract is documented in the Language protocol notes; everything
 * here is node-testable and free of DOM or Tauri dependencies.
 */

import type { HistoryShortcut } from "../../history-shortcuts";

export const LANGUAGE_PLUGIN_ID = "daena.language";
export const LANGUAGE_STATE_EVENT_TYPE = "daena.language/state@1";
/**
 * Largest broker response the webview accepts. The SDK's default is 256 KiB, which a large lexicon's entity and
 * field lists or a long document can pass; Writing uses the same limit for the same reason.
 */
export const LANGUAGE_RPC_MAX_RESPONSE_BYTES = 96 * 1024 * 1024;

export const LANGUAGE_PANES = ["overview", "lexicon", "sounds", "writing", "grammar", "forms", "samples"] as const;
export type LanguagePane = (typeof LANGUAGE_PANES)[number];
export const DEFAULT_LANGUAGE_PANE: LanguagePane = "overview";

export function isLanguagePane(value: unknown): value is LanguagePane {
  return typeof value === "string" && (LANGUAGE_PANES as readonly string[]).includes(value);
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function nonEmpty(value: string | null): string | null {
  return value && value.length > 0 ? value : null;
}

function parseModuleState(raw: string | null): Record<string, unknown> | null {
  if (!raw) return null;
  try {
    const parsed: unknown = JSON.parse(raw);
    return isRecord(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export interface LanguageMountParams {
  projectId: string | null;
  /** Language entity the shell selected; null when none is selected. */
  entityId: string | null;
  /** Pane to show first; falls back to Overview for missing or unknown values. */
  pane: LanguagePane;
  /** Parsed `state` JSON exactly as the shell sent it, or null. */
  moduleState: Record<string, unknown> | null;
}

/** Reads the mount parameters SandboxView appends to the plugin document URL. */
export function parseLanguageMountParams(search: string): LanguageMountParams {
  const params = new URLSearchParams(search);
  const moduleState = parseModuleState(params.get("state"));
  const statePane = moduleState?.pane;
  return {
    projectId: nonEmpty(params.get("project")),
    entityId: nonEmpty(params.get("entityId")),
    pane: isLanguagePane(statePane) ? statePane : DEFAULT_LANGUAGE_PANE,
    moduleState,
  };
}

/** Messages the shell posts into the webview (`plugin_webview_post`). */
export type LanguageHostMessage =
  | { type: "language.pane"; pane: LanguagePane }
  | { type: "language.can-leave"; requestId: string; finalCheck?: boolean }
  /**
   * The shell shows a kept webview again. The webview reads the language and the pane's data again, because
   * another tab may have edited them while it was hidden. `entityId` is the language the tab shows.
   */
  | { type: "language.resume"; entityId: string; pane: LanguagePane };

const MAX_RESUME_ID_LENGTH = 128;

export function parseLanguageHostMessage(value: unknown): LanguageHostMessage | null {
  if (!isRecord(value)) return null;
  if (value.type === "language.pane" && isLanguagePane(value.pane)) {
    return { type: "language.pane", pane: value.pane };
  }
  if (value.type === "language.can-leave" && typeof value.requestId === "string" && value.requestId.length > 0) {
    return {
      type: "language.can-leave",
      requestId: value.requestId,
      ...(value.finalCheck === true ? { finalCheck: true } : {}),
    };
  }
  if (
    value.type === "language.resume" &&
    typeof value.entityId === "string" &&
    value.entityId.length > 0 &&
    value.entityId.length <= MAX_RESUME_ID_LENGTH &&
    isLanguagePane(value.pane)
  ) {
    return { type: "language.resume", entityId: value.entityId, pane: value.pane };
  }
  return null;
}

/**
 * Copy of `src/lib/navigation/tab-shortcuts.ts`. Plugin packages cannot import the shell.
 * `scripts/tab-shortcuts.test.mjs` checks this copy against the shell.
 */
export const TAB_SHORTCUTS = [
  "tab-new",
  "tab-close",
  "tab-reopen",
  "tab-next",
  "tab-previous",
  "tab-move-to-side",
  "tab-focus-left",
  "tab-focus-right",
  "tab-1",
  "tab-2",
  "tab-3",
  "tab-4",
  "tab-5",
  "tab-6",
  "tab-7",
  "tab-8",
  "tab-last",
] as const;

export type TabShortcut = (typeof TAB_SHORTCUTS)[number];

export function isTabShortcut(value: unknown): value is TabShortcut {
  return typeof value === "string" && (TAB_SHORTCUTS as readonly string[]).includes(value);
}

/** A keydown as the mapping reads it. A KeyboardEvent has every field. */
export interface TabKeyPress {
  key: string;
  code?: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  repeat: boolean;
}

const TAB_DIGITS: Readonly<Record<string, TabShortcut>> = {
  "1": "tab-1",
  "2": "tab-2",
  "3": "tab-3",
  "4": "tab-4",
  "5": "tab-5",
  "6": "tab-6",
  "7": "tab-7",
  "8": "tab-8",
  "9": "tab-last",
};

/** Group chords run before editors, dividers and view switchers consume the same keys. */
function tabGroupChord(press: TabKeyPress, isMac: boolean): TabShortcut | null {
  if (!isMac && press.ctrlKey && !press.metaKey && !press.shiftKey) {
    if (!press.altKey && press.key === "\\") return "tab-move-to-side";
    if (press.altKey && press.key === "ArrowLeft") return "tab-focus-left";
    if (press.altKey && press.key === "ArrowRight") return "tab-focus-right";
  }
  return null;
}

/** Consume held chords too, so repeats never reach a divider or an editor. */
export function captureTabGroupShortcut(event: KeyboardEvent, isMac: boolean): TabShortcut | null {
  const group = tabGroupChord(event, isMac);
  if (!group) return null;
  event.preventDefault();
  event.stopPropagation();
  return event.repeat ? null : group;
}

/**
 * The tab shortcut a keydown stands for on this platform, or null.
 * The macOS menu owns new, close, reopen, move and directional focus.
 * Only next and previous allow key repeat.
 */
export function tabShortcutForKey(press: TabKeyPress, isMac: boolean): TabShortcut | null {
  const group = tabGroupChord(press, isMac);
  if (group) return press.repeat ? null : group;
  if (press.altKey) return null;

  // Ctrl+Tab and Ctrl+Shift+Tab on both platforms. The other modifier must not be held.
  if (press.ctrlKey && !press.metaKey && press.key === "Tab") {
    return press.shiftKey ? "tab-previous" : "tab-next";
  }

  // Windows and Linux also cycle with Ctrl+PageDown and Ctrl+PageUp.
  if (!isMac && press.ctrlKey && !press.metaKey && !press.shiftKey) {
    if (press.key === "PageDown") return "tab-next";
    if (press.key === "PageUp") return "tab-previous";
  }

  const platform = isMac ? press.metaKey && !press.ctrlKey : press.ctrlKey && !press.metaKey;
  if (!platform) return null;

  // A shifted digit is not a tab shortcut. ⇧⌘T is the menu's reopen on macOS.
  if (press.shiftKey) {
    if (!isMac && !press.repeat && press.key.toLowerCase() === "t") return "tab-reopen";
    return null;
  }

  if (press.repeat) return null;

  const digit = TAB_DIGITS[press.key];
  if (digit) return digit;

  // ⌘T and ⌘W are menu items on macOS, so the keydown path leaves them alone.
  if (isMac) return null;
  const key = press.key.toLowerCase();
  if (key === "t") return "tab-new";
  if (key === "w") return "tab-close";
  return null;
}

/** Payloads the webview publishes back to the shell as `daena.language/state@1`. */
export type LanguageStatePayload =
  | { kind: "ready"; pane: LanguagePane; entityId: string | null }
  | { kind: "pane"; pane: LanguagePane }
  | { kind: "leave-pending"; requestId: string }
  | { kind: "leave-reply"; requestId: string; allowed: boolean }
  | { kind: "entity-changed"; entityId: string; deleted: boolean }
  | { kind: "export-lexicon"; entityId: string }
  | { kind: "open-link"; href: string }
  | { kind: "open-entity"; entityId: string; newTab?: boolean }
  | { kind: "shortcut"; shortcut: TabShortcut | HistoryShortcut };

export type LeaveStatePayload = Extract<LanguageStatePayload, { kind: "leave-pending" | "leave-reply" }>;

/**
 * What the workspace needs from its host. The plugin entry wires these to the
 * host message channel and the state publisher; the workspace never touches
 * the transport itself. Pane changes are reported through the ModuleContext's
 * `onModuleStateChange`, so they are not part of this bridge.
 */
export interface LanguageWorkspaceBridge {
  /** Subscribes to `language.pane` requests. Returns an unsubscribe function. */
  onPaneRequest(handler: (pane: LanguagePane) => void): () => void;
  /** Subscribes to `language.can-leave` requests. Returns an unsubscribe function. */
  onLeaveRequest(handler: (requestId: string, finalCheck: boolean) => void): () => void;
  /** Subscribes to `language.resume`, sent when a kept webview is shown again. Returns an unsubscribe function. */
  onResume(handler: (entityId: string, pane: LanguagePane) => void): () => void;
  /** Publishes leave progress to the shell. */
  reportLeave(message: LeaveStatePayload): void;
  exportLexicon(entityId: string): Promise<void>;
}

/** Maps the workspace's opaque module state to a `pane` payload, or null when it names no pane. */
export function paneStatePayload(state: Record<string, unknown> | null | undefined): LanguageStatePayload | null {
  return state && isLanguagePane(state.pane) ? { kind: "pane", pane: state.pane } : null;
}

export interface LanguageRpcPublisher {
  call<T>(method: string, payload: unknown): Promise<T>;
}

/**
 * Builds the function that publishes Language state to the shell. Publishing
 * never throws into the caller: a failed publish must not fail the edit that
 * triggered it, so errors are reported to `onError` instead.
 */
export function createLanguageStatePublisher(
  rpc: LanguageRpcPublisher,
  onError: (cause: unknown) => void = () => undefined,
): (payload: LanguageStatePayload) => Promise<void> {
  return async (payload) => {
    try {
      await rpc.call("event.publish", { type: LANGUAGE_STATE_EVENT_TYPE, payload });
    } catch (cause) {
      onError(cause);
    }
  };
}

/**
 * Picks Language's effective manifest from `schema.list`. The bundled
 * manifest.json carries unqualified entity type ids, which never match stored
 * entities, so it is only a fallback for hosts that do not list Language.
 */
export function pickLanguageManifest<T extends { id: string }>(manifests: readonly T[], fallback: T): T {
  return manifests.find((manifest) => manifest.id === LANGUAGE_PLUGIN_ID) ?? fallback;
}
