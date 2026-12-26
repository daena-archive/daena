<script lang="ts">
import { pluginText } from "../../plugin-i18n.ts";
import { onMount } from "svelte";
import DetailsToggle from "../../../../src/lib/entity-lifecycle/DetailsToggle.svelte";
import EntryActions from "../../../../src/lib/editor/EntryActions.svelte";
import { ENTITY_ACTIONS } from "../../../../src/lib/entity-lifecycle/vocabulary.ts";
import RichTextEditor from "../../../../src/lib/editor/RichTextEditor.svelte";
import MarkdownArticle from "../../../../src/lib/markdown/MarkdownArticle.svelte";
import { aiActionRequest, instructionFor } from "../../../../src/lib/ai/promptTemplates.ts";
import { validateAiProposal } from "../../../../src/lib/ai/proposal.ts";
import { normalizeDocument } from "../../../../src/lib/markdown/normalize.ts";
import { defaultEditorHost } from "../../../../src/lib/editor/host.ts";
import AiRewriteDialog from "./AiRewriteDialog.svelte";
import {
  WRITING_AI_GENERATE_POSITION_MESSAGE,
  WRITING_AI_REWRITE_POSITION_MESSAGE,
  WRITING_AI_STALE_MESSAGE,
  aiAcceptGuard,
  type WritingAiMode,
} from "./ai-flow.ts";
import { createDraftSync } from "./draft-sync.ts";
import { decideWritingLoad, revisionAfterSaved, WRITING_HELD_TEXT_MESSAGE } from "./load-rule.ts";
import {
  entityIdsInMarkdown,
  loadWritingDocument,
  type WritingDocument,
  type WritingDocumentRpc,
} from "./document-source.ts";
import {
  isEditableKeyTarget,
  captureTabGroupShortcut,
  tabShortcutForKey,
  writingShortcutForKey,
  type WritingAiTemplate,
  type WritingConflictAction,
  type WritingHostMessage,
  type WritingMode,
  type WritingWorkspaceBridge,
} from "./plugin-protocol.ts";

/**
 * The Writing editor. The shell selects the entry and posts `writing.load`; this component stays mounted
 * across loads. It shows the entry with the shared rich-text editor and hands every change to the shell as a
 * draft. It never saves: the shell does, and answers with `writing.saved`, `writing.conflict` or
 * `writing.save-error`. The AI rewrite and generate flow runs here, through the broker (see AiRewriteDialog).
 */
let {
  rpc,
  bridge,
  initialEntityId = null,
}: { rpc: WritingDocumentRpc; bridge: WritingWorkspaceBridge; initialEntityId?: string | null } = $props();

type MentionedEntity = { id: string; name: string; deleted: boolean };
/**
 * One load of one entry. A load that names another entity or revision gets a new view (and so a fresh editor).
 * A load that names this entity and the revision in `shownRevision` keeps the view (see `startLoad`).
 */
type View = WritingDocument & { token: string; placeholder: string; shownRevision: string };

let loading = $state(false);
let loadError = $state("");
let view = $state<View | null>(null);
let mentioned = $state<MentionedEntity[]>([]);
let referenceToken = "";
let referenceUpdates = $state.raw(new Map<string, MentionedEntity>());
const displayedReferences = $derived.by(() => {
  const names = new Map(mentioned.map((entry) => [entry.id, entry]));
  if (view?.token === referenceToken) for (const [id, entry] of referenceUpdates) names.set(id, entry);
  return [...names.values()];
});
/** True once an entity was requested; before that the pane shows the "select an entry" state. */
let requested = $state(false);
/** The shell's say on editing; also false while an entry loads or a conflict is shown. */
let shellEditable = $state(false);
let mode = $state<WritingMode>("edit");
let modeChosen = false;
/**
 * The editor's full screen. The shell expands this webview's slot to the window while it is on, so the editor
 * only has to fill its own document. Article and Edit stay in this component, so they need no round trip.
 */
let fullscreen = $state(false);
let conflict = $state<{ message: string; canOverwrite: boolean } | null>(null);
let saveError = $state("");
/**
 * True after a load named another entity or revision while the editor held text the shell never received. The
 * editor stays, still under its old token, and every later load keeps it too until one names the entity and
 * revision it shows. Counted as unsent text, so nothing replaces the editor while it is set.
 */
let heldText = false;
/** Text waiting to be published, then published and waiting for the shell's `writing.saved`. */
let pending = $state(false);
let awaitingSave = $state(false);
let savedNote = $state(false);
let detailsOpen = $state(false);
let detailsButton = $state<HTMLButtonElement | null>(null);
let focusRequested = $state<"editor" | "details" | null>(null);
let editorRef = $state<{
  focusEditor: () => void;
  flushPendingChanges: () => void;
  insertAiTextAtRequest: (value: string) => string | null;
  replaceAiTextWithMarkdown: (value: string) => string | null;
} | null>(null);
let loadSeq = 0;
/** The project's AI state, as the shell last posted it (`writing.ai-state`). AI is off until it arrives. */
let aiState = $state<{ enabled: boolean; providerName: string; templates: WritingAiTemplate[] }>({
  enabled: false,
  providerName: "",
  templates: [],
});
/** The open AI dialog and what it was opened for. Any new load of an entry closes it. */
type AiDialog = {
  mode: WritingAiMode;
  instruction: string;
  selectionMarkdown: string;
  selectionPlain: string;
  generationContext: string;
  entityId: string;
  entityName: string;
  token: string;
};
let aiDialog = $state<AiDialog | null>(null);
/** The entry, load and text the current AI run started against; a proposal is applied only if all still hold. */
let aiSnapshot: { entityId: string; token: string; markdown: string } | null = null;

const sync = createDraftSync({
  publish: (payload) => bridge.publish(payload),
  transfer: (text) => bridge.transferText(text),
  onError: (cause) => console.warn("A Writing draft could not be sent", cause),
  onPending: (waiting) => {
    pending = waiting;
    if (waiting) {
      awaitingSave = false;
      savedNote = false;
    } else {
      awaitingSave = true;
    }
  },
});

const editable = $derived(shellEditable && !loading && !conflict && view !== null && aiDialog === null);
const statusLabel = $derived(pending ? $pluginText("Unsaved changes") : awaitingSave ? $pluginText("Saving…") : savedNote ? $pluginText("Saved") : "");

/** True while the editor holds text the shell has not received, or held back after an earlier load. */
function textWouldBeLost(): boolean {
  editorRef?.flushPendingChanges();
  return sync.hasUnsent() || heldText;
}

// Native focus activates the webview. A newly mounted document still has
// its body selected, and the editor may be waiting for the broker.
function focusRequestedEditor() {
  if (!focusRequested || loading || !document.hasFocus()) return;
  if (focusRequested === "details") {
    focusRequested = null;
    detailsButton?.focus();
    return;
  }
  if (editable && mode === "edit" && !editorRef) return;
  focusRequested = null;
  if (editable && mode === "edit" && document.activeElement === document.body) editorRef?.focusEditor();
}

$effect(focusRequestedEditor);

function startLoad(message: Extract<WritingHostMessage, { type: "writing.load" }>) {
  focusRequested = null;
  // Changes the editor has not reported yet count as unsent text, so they are collected before deciding.
  const decision = decideWritingLoad({
    current: view ? { entityId: view.entityId, shownRevision: view.shownRevision } : null,
    unsent: textWouldBeLost(),
    incoming: { entityId: message.entityId, revision: message.revision },
  });
  if (decision.action === "keep" && view) {
    keepEditor(view, message, decision.republish);
    return;
  }
  if (decision.action === "hold" && view) {
    holdEditor();
    return;
  }
  const seq = ++loadSeq;
  // A new load replaces the entry or its text, so a proposal made for the old one no longer fits.
  closeAiDialog();
  // Nothing is unsent here (see decideWritingLoad), so there is nothing to discard.
  sync.reset();
  heldText = false;
  awaitingSave = false;
  savedNote = false;
  conflict = null;
  saveError = "";
  shellEditable = message.editable;
  if (!modeChosen) {
    mode = message.mode;
    modeChosen = true;
  }
  void show(seq, message);
}

/**
 * The load names the entity and revision the editor shows: the text is the same, so the editor, its undo history
 * and its selection stay. The new load token is adopted (drafts carry it) and the shell's editable flag and
 * placeholder are applied. The reading mode is the user's choice inside this webview and is not reset. An open AI
 * dialog stays: the pooled session can finish its request and the proposal still fits this text.
 */
function keepEditor(source: View, message: Extract<WritingHostMessage, { type: "writing.load" }>, republish: boolean) {
  // Invalidates a load still in flight for another entry, so it cannot replace the editor that was just kept.
  const seq = ++loadSeq;
  loading = false;
  loadError = "";
  requested = true;
  source.token = message.token;
  source.placeholder = message.placeholder;
  if (aiDialog) aiDialog.token = message.token;
  if (aiSnapshot) aiSnapshot.token = message.token;
  awaitingSave = false;
  savedNote = false;
  conflict = null;
  saveError = "";
  shellEditable = message.editable;
  if (!modeChosen) {
    mode = message.mode;
    modeChosen = true;
  }
  if (republish) {
    // Whatever was unsent (or held back by an earlier load) belongs to this entity and revision again, so it is
    // sent under the new token. `source.markdown` is the editor's latest text.
    heldText = false;
    sync.change(source.entityId, source.token, source.markdown);
    void sync.publishNow();
  }
  void resolveMentions(seq, source.markdown);
  void refreshTitle(seq, source);
}

/**
 * The load names another entity or revision while text is unsent. The editor and its text stay and the failure is
 * reported; the text is not published, because the shell would drop a draft under a token that is no longer the
 * editor's, and a draft under the new one would overwrite a revision this editor never saw.
 */
function holdEditor() {
  ++loadSeq;
  loading = false;
  loadError = "";
  heldText = true;
  saveError = WRITING_HELD_TEXT_MESSAGE;
}

/** A rename made while this editor was hidden is not announced to it, so a kept editor reads the name again. */
async function refreshTitle(seq: number, source: View) {
  try {
    const entity = await rpc.call<{ name?: string; deleted?: boolean } | null>("entity.get", { id: source.entityId });
    if (seq !== loadSeq || source !== view || !entity || entity.deleted === true) return;
    if (typeof entity.name === "string" && entity.name !== "") source.title = entity.name;
  } catch {
    // The header keeps the name it had.
  }
}

async function show(seq: number, message: Extract<WritingHostMessage, { type: "writing.load" }>) {
  requested = true;
  loading = true;
  loadError = "";
  try {
    const document = await loadWritingDocument(rpc, message.entityId, normalizeDocument);
    if (seq !== loadSeq) return;
    // Text typed while the entry loaded must not go with the editor it was typed into.
    if (view && textWouldBeLost()) return holdEditor();
    view = document
      ? { ...document, token: message.token, placeholder: message.placeholder, shownRevision: message.revision }
      : null;
    if (!document) loadError = $pluginText("This entry is no longer available.");
    mentioned = [];
    if (document) void resolveMentions(seq, document.markdown);
  } catch (cause) {
    if (seq !== loadSeq) return;
    if (view && textWouldBeLost()) return holdEditor();
    view = null;
    mentioned = [];
    loadError = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (seq === loadSeq) loading = false;
  }
}

/** Entity references render as missing unless their names are known, so names are looked up like the editor does. */
async function resolveMentions(seq: number, markdown: string) {
  const ids = entityIdsInMarkdown(markdown);
  const resolve = defaultEditorHost()?.resolveEntityNames;
  if (ids.length === 0 || !resolve) return;
  try {
    const names = await resolve(ids);
    if (seq !== loadSeq) return;
    mentioned = Object.entries(names).map(([id, name]) => ({ id, name, deleted: false }));
  } catch {
    // The references keep the labels the text gives them.
  }
}

/**
 * Editor output for `source`. Changes from an editor that a newer load replaced are dropped; changes made
 * while the editor is read-only for the shell's reasons (a conflict, say) are still the user's text and go on.
 */
function handleChange(source: View, markdown: string) {
  if (source !== view) return;
  // The editor treats `value` as its source of truth when it is not focused, so it follows what it emitted.
  source.markdown = markdown;
  sync.change(source.entityId, source.token, markdown);
}

function publishNow() {
  editorRef?.flushPendingChanges();
  void sync.publishNow();
}

function setMode(next: WritingMode) {
  if (next === mode) return;
  // Leaving the editor sends what it holds without waiting for the pause, like the shell's flush.
  if (mode === "edit") publishNow();
  mode = next;
  if (next === "read" && view) void resolveMentions(loadSeq, view.markdown);
}

function closeAiDialog() {
  aiDialog = null;
  aiSnapshot = null;
}

/** The editor's AI menu: opens the dialog for the chosen template, with the selection or cursor context it sent. */
function openAiAction(action: string, markdown: string, plainText: string, context: string) {
  if (!aiState.enabled || !view || aiDialog) return;
  const request = aiActionRequest(aiState.templates, action, markdown, plainText, context);
  if (!request) return;
  aiDialog = {
    ...request,
    instruction: instructionFor(aiState.templates, action),
    entityId: view.entityId,
    entityName: view.title,
    token: view.token,
  };
}

/**
 * Before a run: the editor's pending changes reach the shell now, not after the idle pause, and the text they
 * make is what the run starts against. Resolves to that text, or null when the dialog or the entry moved on.
 */
async function prepareAiRun(): Promise<string | null> {
  const dialog = aiDialog;
  if (!dialog || !view || view.entityId !== dialog.entityId || view.token !== dialog.token) return null;
  editorRef?.flushPendingChanges();
  await sync.publishNow();
  if (aiDialog !== dialog || !view || view.token !== dialog.token) return null;
  // The shell's own path stops when it cannot save first; a draft the shell did not get is still waiting here.
  if (sync.hasUnsent()) throw new Error($pluginText("Your latest changes could not be sent to be saved. Try again in a moment."));
  aiSnapshot = { entityId: view.entityId, token: view.token, markdown: view.markdown };
  return view.markdown;
}

/**
 * Applies an accepted proposal to the editor, then hands the new text to the shell at once. Resolves to the
 * message to show when it cannot be applied, else null; the dialog closes.
 */
async function acceptAiProposal(proposal: string, unchanged: () => boolean): Promise<string | null> {
  const dialog = aiDialog;
  const snapshot = aiSnapshot;
  if (!dialog || !snapshot || !view) return WRITING_AI_STALE_MESSAGE;
  const token = view.token;
  const current = () =>
    view &&
    view.token === token &&
    aiDialog === dialog &&
    aiSnapshot === snapshot &&
    aiState.enabled &&
    shellEditable &&
    !loading &&
    !conflict &&
    !heldText &&
    !saveError &&
    !aiAcceptGuard({
      source: snapshot,
      current: { entityId: view.entityId, token: view.token, markdown: view.markdown },
    });
  editorRef?.flushPendingChanges();
  if (!current()) return WRITING_AI_STALE_MESSAGE;
  const invalid = validateAiProposal(proposal);
  if (invalid) return invalid;

  // Another pane may have committed without a reload reaching this webview.
  // Check before consuming the captured selection. The shell still compares
  // revisions atomically when it saves the accepted text.
  let revision: string;
  try {
    const documents = await rpc.call<{ revision: string }[]>("document.list", { entityId: snapshot.entityId });
    revision = documents[0]?.revision ?? "";
  } catch {
    return $pluginText("Could not check the latest document. Try accepting again.");
  }
  editorRef?.flushPendingChanges();
  if (!current() || revision !== view.shownRevision) return WRITING_AI_STALE_MESSAGE;
  if (!unchanged()) return $pluginText("The proposal changed. Review it and accept again.");
  const next =
    dialog.mode === "generate"
      ? editorRef?.insertAiTextAtRequest(proposal)
      : editorRef?.replaceAiTextWithMarkdown(proposal);
  if (next === null || next === undefined) {
    return dialog.mode === "generate" ? WRITING_AI_GENERATE_POSITION_MESSAGE : WRITING_AI_REWRITE_POSITION_MESSAGE;
  }
  // The replace path does not report its change through the editor, so the text is recorded here.
  handleChange(view, next);
  closeAiDialog();
  await sync.publishNow();
  return null;
}

function chooseConflict(action: WritingConflictAction) {
  if (!view) return;
  void bridge.publish({ kind: "conflict-action", entityId: view.entityId, token: view.token, action });
}

/** The editor's full screen toggle, and Escape inside the editor, both come through here; the shell follows. */
function setFullscreen(next: boolean) {
  if (next === fullscreen) return;
  fullscreen = next;
  if (view) void bridge.publish({ kind: "fullscreen", entityId: view.entityId, on: next });
}

/** Rename and archive run in the shell, which checks the entry is still the selection and shows its dialogs. */
function requestRename() {
  if (view) void bridge.publish({ kind: "request-rename", entityId: view.entityId });
}

function requestArchive() {
  if (view) void bridge.publish({ kind: "request-archive", entityId: view.entityId });
}

/** Links leave through the shell; anchors inside the article stay in the page. */
function handleArticleClick(event: MouseEvent) {
  const anchor = (event.target as Element | null)?.closest?.("a[href]");
  if (!anchor) return;
  const href = anchor.getAttribute("href") ?? "";
  if (href.startsWith("#")) return;
  event.preventDefault();
  if (/^(?:https?:|mailto:)/i.test(href)) void bridge.publish({ kind: "open-link", href });
}

function handleHostMessage(message: WritingHostMessage) {
  switch (message.type) {
    case "writing.load":
      referenceToken = message.token;
      referenceUpdates = new Map();
      startLoad(message);
      return;
    case "writing.reference": {
      if (message.token !== referenceToken) return;
      const { id, name, deleted } = message;
      referenceUpdates = new Map(referenceUpdates).set(id, { id, name, deleted });
      return;
    }
    case "writing.details":
      if (message.token === referenceToken) detailsOpen = message.open;
      return;
    case "writing.focus":
      focusRequested = message.target ?? "editor";
      return;
    case "writing.flush":
      // Pending editor changes become a draft first; the reply carries it, or null when nothing is unsent.
      editorRef?.flushPendingChanges();
      void sync.flush(message.requestId);
      return;
    case "writing.editable":
      shellEditable = message.editable;
      // The shell is editable only when it holds no conflict, so a banner left over from one is stale.
      if (message.editable) conflict = null;
      return;
    case "writing.saved":
      if (!view || message.entityId !== view.entityId) return;
      conflict = null;
      // A held editor keeps its error: its text is not what the shell saved.
      if (!heldText) saveError = "";
      // The saved revision is the one the next load will name, so the editor is kept on return (see load-rule.ts).
      const revision = revisionAfterSaved(
        { entityId: view.entityId, shownRevision: view.shownRevision },
        message,
        sync.hasUnsent() || heldText,
      );
      if (revision !== null) view.shownRevision = revision;
      if (!sync.hasUnsent() && !heldText) {
        awaitingSave = false;
        savedNote = true;
      }
      return;
    case "writing.conflict":
      if (message.entityId !== view?.entityId) return;
      conflict = { message: message.message, canOverwrite: message.canOverwrite };
      return;
    case "writing.save-error":
      if (message.entityId !== view?.entityId) return;
      saveError = message.message;
      return;
    case "writing.ai-state":
      if (!message.enabled) closeAiDialog();
      aiState = { enabled: message.enabled, providerName: message.providerName, templates: message.templates };
      return;
    case "writing.fullscreen":
      // The shell ends the full screen (selection change, navigation, Escape in the shell). Nothing is sent back.
      fullscreen = message.on;
      return;
    case "writing.title":
      // Mutated rather than replaced: the editor is keyed on the view object, and replacing it would remount it.
      if (view && message.entityId === view.entityId) view.title = message.title;
      return;
  }
}

onMount(() => {
  if (initialEntityId) {
    // The shell posts writing.load for the selection once the webview reports ready; this only shows progress.
    requested = true;
    loading = true;
  }
  const off = bridge.onHostMessage(handleHostMessage);
  // Key events in this webview never reach the shell, so the shortcuts the shell owns are forwarded instead.
  const mac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
  const handleGroupKey = (event: KeyboardEvent) => {
    const shortcut = captureTabGroupShortcut(event, mac);
    if (!shortcut) return;
    void bridge.publish({ kind: "shortcut", shortcut });
  };
  const handleShortcutKey = (event: KeyboardEvent) => {
    if (event.key === "Escape" && !event.isComposing && view && detailsOpen && !fullscreen) {
      // The editor may consume Escape for a search or menu in its own window handler.
      const { entityId, token } = view;
      requestAnimationFrame(() => {
        if (!event.defaultPrevented && view?.token === token && detailsOpen)
          void bridge.publish({ kind: "request-details", entityId, token, source: "escape" });
      });
      return;
    }
    const press = {
      key: event.key,
      code: event.code,
      metaKey: event.metaKey,
      ctrlKey: event.ctrlKey,
      altKey: event.altKey,
      shiftKey: event.shiftKey,
      repeat: event.repeat,
      editable: isEditableKeyTarget(event.target),
    };
    const shortcut =
      tabShortcutForKey(press, mac) ??
      writingShortcutForKey({
        key: event.key,
        metaKey: event.metaKey,
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
        repeat: event.repeat,
        editable: isEditableKeyTarget(event.target),
      });
    if (shortcut === null) return;
    event.preventDefault();
    void bridge.publish({ kind: "shortcut", shortcut });
  };
  const cancelFocus = () => {
    focusRequested = null;
  };
  window.addEventListener("focus", focusRequestedEditor);
  window.addEventListener("blur", cancelFocus);
  window.addEventListener("pointerdown", cancelFocus, true);
  window.addEventListener("keydown", handleGroupKey, true);
  window.addEventListener("keydown", handleShortcutKey);
  return () => {
    off();
    window.removeEventListener("focus", focusRequestedEditor);
    window.removeEventListener("blur", cancelFocus);
    window.removeEventListener("pointerdown", cancelFocus, true);
    window.removeEventListener("keydown", handleGroupKey, true);
    window.removeEventListener("keydown", handleShortcutKey);
    sync.dispose();
  };
});
</script>

<section class="writing-workspace">
  <div class="writing-panel" class:is-fullscreen={fullscreen}>
    {#if view}
      {@const source = view}
      <header class="writing-header">
        <h2 title={source.title} ondblclick={requestRename}>{source.title}</h2>
        <div class="writing-controls">
          <div class="writing-mode-toggle" aria-label={$pluginText("Document mode")}>
            <button
              type="button"
              class:active={mode === "read"}
              aria-pressed={mode === "read"}
              onclick={() => setMode("read")}>{$pluginText("Article")}</button
            ><button
              type="button"
              class:active={mode === "edit"}
              aria-pressed={mode === "edit"}
              onclick={() => setMode("edit")}>{$pluginText("Edit")}</button>
          </div>
          {#if !fullscreen}
            <DetailsToggle
              bind:element={detailsButton}
              open={detailsOpen}
              onToggle={() =>
                void bridge.publish({
                  kind: "request-details",
                  entityId: source.entityId,
                  token: source.token,
                  source: "button",
                })} />
          {/if}
          <EntryActions name={source.title} onEdit={requestRename}>
            <button type="button" onclick={requestArchive}>{ENTITY_ACTIONS.archive}</button>
          </EntryActions>
          <span class="writing-status" role="status" aria-live="polite">{statusLabel}</span>
        </div>
      </header>
      {#if conflict}
        <div class="writing-conflict" role="alert">
          <div class="writing-conflict-copy">
            <strong
              >{conflict.canOverwrite ? $pluginText("This entry changed elsewhere") : $pluginText("Canonical source needs attention")}</strong>
            <p>{conflict.message}</p>
          </div>
          <div class="writing-conflict-actions">
            <button type="button" onclick={() => chooseConflict("reload")}>{$pluginText("Reload disk")}</button>
            <button type="button" disabled={!conflict.canOverwrite} onclick={() => chooseConflict("overwrite")}
              >{$pluginText("Keep mine (overwrite)")}</button>
            <button type="button" onclick={() => chooseConflict("recovery")}>{$pluginText("Save recovery copy")}</button>
          </div>
        </div>
      {/if}
      {#if saveError}
        <p class="writing-save-error" role="alert">{saveError}</p>
      {/if}
      {#if mode === "read"}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="writing-scroll" onclick={handleArticleClick}>
          {#key source}
            <MarkdownArticle
              markdown={source.markdown}
              entities={displayedReferences}
              onOpenEntity={(entityId, intent) =>
                void bridge.publish(
                  intent === "new-tab"
                    ? { kind: "open-entity", entityId, newTab: true }
                    : { kind: "open-entity", entityId },
                )} />
          {/key}
        </div>
      {:else}
        <div class="writing-editor">
          {#key source}
            <RichTextEditor
              bind:this={editorRef}
              referenceLabels={displayedReferences}
              value={source.markdown}
              entityId={source.entityId}
              defaultNamespace="writing"
              {editable}
              {fullscreen}
              placeholder={source.placeholder}
              aiEnabled={aiState.enabled}
              aiTemplates={aiState.templates}
              onAiRequest={openAiAction}
              onChange={(markdown) => handleChange(source, markdown)}
              onFullscreenChange={setFullscreen}
              onSaveRequest={publishNow} />
          {/key}
        </div>
      {/if}
    {:else if loadError}
      <p class="writing-state writing-error" role="alert">{loadError}</p>
    {:else if loading}
      <p class="writing-state" role="status" aria-live="polite">{$pluginText("Loading entry…")}</p>
    {:else}
      <div class="writing-state" role="status">
        <h3>{requested ? $pluginText("Nothing to show.") : $pluginText("Your draft is waiting.")}</h3>
        <p>{$pluginText("Select an entry from the collection, or create something new to begin writing.")}</p>
      </div>
    {/if}
  </div>
  {#if aiDialog}
    <AiRewriteDialog
      {rpc}
      providerName={aiState.providerName}
      refreshToken={aiDialog.token}
      mode={aiDialog.mode}
      instruction={aiDialog.instruction}
      selectionMarkdown={aiDialog.selectionMarkdown}
      selectionPlain={aiDialog.selectionPlain}
      generationContext={aiDialog.generationContext}
      entityId={aiDialog.entityId}
      entityName={aiDialog.entityName}
      prepare={prepareAiRun}
      accept={acceptAiProposal}
      onClose={closeAiDialog} />
  {/if}
</section>

<style>
.writing-workspace {
  display: block;
  height: 100%;
  min-height: 0;
  color: var(--ink);
}
.writing-panel {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  height: 100%;
  overflow: hidden;
  /* The shell runs this webview flush to the window's bottom edge, so the panel has no bottom edge. */
  border: 1px solid var(--line);
  border-bottom: 0;
  border-radius: 12px 12px 0 0;
  background: var(--surface);
  padding: 24px 25px 0;
  box-shadow: var(--shadow-sm, 0 2px 8px rgba(38, 42, 33, 0.05));
  box-sizing: border-box;
}
.writing-header {
  display: flex;
  flex-wrap: wrap;
  flex: 0 0 auto;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 14px;
}
.writing-header h2 {
  min-width: 0;
  flex: 1 1 10rem;
  margin: 0;
  color: var(--ink);
  font-family: var(--font-display, Georgia, serif);
  font-size: 28px;
  line-height: 1.2;
  display: -webkit-box;
  line-clamp: 2;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.writing-controls {
  display: flex;
  max-width: 100%;
  width: max-content;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 4px 8px;
}
.writing-status {
  flex-basis: 100%;
  text-align: end;
  min-height: 14px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.writing-mode-toggle {
  display: flex;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--canvas);
}
.writing-mode-toggle button {
  min-height: calc(var(--control-min-height) - 6px);
  padding: 4px 10px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
  font: var(--type-control);
}
.writing-mode-toggle button.active {
  background: var(--surface);
  box-shadow: inset 0 0 0 1px var(--control-border);
  font-weight: 600;
  color: var(--ink);
}
.writing-conflict {
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 16px;
  margin-bottom: 12px;
  padding: 10px 12px;
  border: 1px solid var(--theme-warning-border, #d9a46a);
  border-left-width: 3px;
  border-radius: 8px;
  background: var(--theme-warning-bg, #fff8ee);
  font-size: 12px;
  line-height: 1.45;
}
.writing-conflict-copy strong {
  color: var(--ink);
}
.writing-conflict-copy p {
  margin: 2px 0 0;
  color: var(--ink-soft);
}
.writing-conflict-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.writing-conflict-actions button {
  padding: 7px 10px;
  border: 1px solid var(--theme-warning-border, #ded8cd);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink-soft);
  cursor: pointer;
  font-size: 12px;
}
.writing-conflict-actions button:hover:not(:disabled) {
  background: var(--surface-muted);
  color: var(--ink);
}
.writing-conflict-actions button:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}
.writing-save-error {
  flex: 0 0 auto;
  margin: 0 0 12px;
  color: var(--danger);
  font-size: 12px;
}
/* The editor fills the panel and scrolls inside itself; a scrolling document would draw the macOS scroll-edge effect. */
.writing-editor {
  display: flex;
  min-height: 0;
  flex: 1 1 auto;
  flex-direction: column;
}
.writing-editor :global(.editor-content) {
  min-height: 0;
  overflow: auto;
}
.writing-editor :global(.editor-shell) {
  grid-template-rows: auto auto minmax(0, 1fr) auto;
  min-height: 0;
  flex: 1 1 auto;
}
/* Full screen: the shell has expanded this webview to the window, so the panel drops its chrome and centres
   the header and editor the way the shell's full-screen editor does. */
.writing-panel.is-fullscreen {
  padding: 28px clamp(22px, 5vw, 72px) 0;
  border: 0;
  border-radius: 0;
  box-shadow: none;
}
.writing-panel.is-fullscreen .writing-header,
.writing-panel.is-fullscreen .writing-editor,
.writing-panel.is-fullscreen .writing-scroll,
.writing-panel.is-fullscreen .writing-conflict,
.writing-panel.is-fullscreen .writing-save-error {
  width: min(1120px, 100%);
  align-self: center;
}
.writing-scroll {
  min-height: 0;
  flex: 1 1 auto;
  overflow: auto;
  padding-bottom: 24px;
}
.writing-state {
  margin: auto;
  max-width: 420px;
  color: var(--ink-soft);
  text-align: center;
}
.writing-state h3 {
  margin: 0 0 6px;
  color: var(--ink);
  font-family: var(--font-display, Georgia, serif);
}
.writing-state p {
  margin: 0;
}
.writing-error {
  color: var(--danger);
}
@media (max-width: 760px) {
  .writing-header h2 {
    font-size: 22px;
  }
  .writing-header {
    gap: 8px;
    padding-bottom: 8px;
  }
  .writing-panel {
    padding: 12px 14px 0;
  }
}
</style>
