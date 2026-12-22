<script lang="ts">
import { untrack } from "svelte";
import { messages } from "../../../../../src/lib/i18n/index.ts";
import { pluginText } from "../i18n.ts";
import type { EntityRecord, EntitySummary, ModuleContext, ModuleManifest } from "../../../../module-api/src/index";
import type { FieldDefinition } from "../../../../plugin-sdk/src/generated";
import RichTextEditor from "../../../../../src/lib/editor/RichTextEditor.svelte";
import { archiveConfirmOptions, archivePendingLabel } from "../../../../../src/lib/entity-lifecycle/archive.ts";
import { MUTATION_STATUS } from "../../../../../src/lib/entity-lifecycle/vocabulary.ts";
import { confirm } from "../confirm.svelte";
import manifestJson from "../../manifest.json";

const manifest = manifestJson as unknown as ModuleManifest;

let {
  context,
  selectedLanguage,
  active,
  refreshToken = 0,
  registerLeaveGuard,
  onLanguageChanged,
  onLanguageArchived,
}: {
  context: ModuleContext;
  selectedLanguage: EntitySummary | null;
  active: boolean;
  /** Bumped when the host shows this webview again (`language.resume`): the language is read again. */
  refreshToken?: number;
  registerLeaveGuard: (guard: (() => Promise<boolean> | boolean) | null) => void;
  onLanguageChanged: (language: EntitySummary) => void;
  onLanguageArchived: (languageId: string) => void;
} = $props();

const overviewFieldDefinitions = manifest.schemas
  .flatMap((schema) => schema.fields)
  .filter((field) => !field.relationshipType);

const FIELD_HINTS: Record<string, string> = {
  nativeName: "Name used by its speakers",
  aliases: "Alternative names, separated by commas",
  status: "e.g. living, ceremonial, extinct",
  family: "Parent family or related language group",
  writingSystem: "Primary script or orthography",
};

let cancelled = $state(false);
let overviewEntity = $state<EntityRecord | null>(null);
let overviewName = $state("");
let overviewFields: Record<string, unknown> = $state({});
let overviewSavedFields: Record<string, unknown> = $state({});
let overviewFieldRevisions: Record<string, string> = $state({});
let overviewDocument = $state("");
let overviewSavedDocument = $state("");
let overviewDocumentRevision = $state("");
let overviewLoading = $state(false);
let overviewSaving = $state(false);
let overviewDeleting = $state(false);
let overviewDirty = $state(false);
let notesEditor: ReturnType<typeof RichTextEditor> | undefined = $state();
let overviewError = $state("");
let overviewRequest = $state(0);
let overviewAutosaveTimer = $state<number | null>(null);
let autosaveDeadline: number | null = null;
let pendingVerification: { name: string; fields: Record<string, unknown>; document: string } | null = null;

let lastLoadedLanguage: string | null = null;
let lastRefreshToken = 0;

$effect(() => {
  const languageId = selectedLanguage?.id ?? null;
  const refresh = refreshToken;
  void languageId;
  if (!active) return;
  if (languageId === lastLoadedLanguage) {
    if (refresh === lastRefreshToken) return;
    // The host showed this webview again: another tab may have changed the language. Edits made here are kept.
    if (untrack(() => overviewDirty || overviewSaving)) return;
    lastRefreshToken = refresh;
    untrack(() => void loadOverview({ quiet: true }));
    return;
  }
  lastLoadedLanguage = languageId;
  lastRefreshToken = refresh;
  void loadOverview();
});

$effect(() => {
  if (!active) return;
  registerLeaveGuard(() => tryLeaveOverview((message) => confirm($pluginText("Unsaved changes"), message)));
  return () => {
    registerLeaveGuard(null);
  };
});

$effect(() => {
  return () => {
    cancelled = true;
    if (overviewAutosaveTimer !== null) window.clearTimeout(overviewAutosaveTimer);
    overviewAutosaveTimer = null;
  };
});

function clearOverviewAutosave() {
  if (overviewAutosaveTimer !== null) window.clearTimeout(overviewAutosaveTimer);
  overviewAutosaveTimer = null;
  autosaveDeadline = null;
}

async function tryLeaveOverview(confirmLeave: (message: string) => Promise<boolean> | boolean) {
  notesEditor?.flushPendingChanges();
  if (overviewSaving) return false;
  if (!overviewDirty) {
    clearOverviewAutosave();
    return true;
  }
  const saved = await saveOverview();
  notesEditor?.flushPendingChanges();
  if (saved && !overviewDirty) return true;
  if (!overviewError) return false;
  const allowed = await confirmLeave(
    $pluginText("Language details could not be saved. Leave and discard these changes?"),
  );
  if (allowed) {
    clearOverviewAutosave();
    pendingVerification = null;
    overviewDirty = false;
    overviewError = "";
  }
  return allowed;
}

function syncOverviewDirty() {
  const nameDirty = overviewName.trim() !== overviewEntity?.name;
  const fieldsDirty = overviewFieldDefinitions.some(
    (definition) =>
      JSON.stringify(overviewFields[definition.key] ?? "") !==
      JSON.stringify(overviewSavedFields[definition.key] ?? ""),
  );
  overviewDirty = !!pendingVerification || nameDirty || fieldsDirty || overviewDocument !== overviewSavedDocument;
}

function scheduleOverviewAutosave() {
  if (!overviewDirty || !selectedLanguage || !overviewEntity || overviewDeleting) {
    if (!overviewDirty) clearOverviewAutosave();
    return;
  }
  if (overviewSaving) return;
  const now = performance.now();
  autosaveDeadline ??= now + 4500;
  if (overviewAutosaveTimer !== null) window.clearTimeout(overviewAutosaveTimer);
  overviewAutosaveTimer = window.setTimeout(
    () => {
      overviewAutosaveTimer = null;
      void saveOverview();
    },
    Math.min(800, Math.max(0, autosaveDeadline - now)),
  );
}

function onOverviewNameInput(value: string) {
  overviewName = value;
  syncOverviewDirty();
  scheduleOverviewAutosave();
}

function onOverviewFieldInput(definition: FieldDefinition, raw: string) {
  overviewFields = {
    ...overviewFields,
    [definition.key]: definition.multiple
      ? raw
          .split(/[,\n]/)
          .map((item) => item.trim())
          .filter(Boolean)
      : raw,
  };
  syncOverviewDirty();
  scheduleOverviewAutosave();
}

function onOverviewDocumentInput(value: string) {
  overviewDocument = value;
  syncOverviewDirty();
  scheduleOverviewAutosave();
}

/**
 * `quiet` refreshes on resume without swapping the form out. Swapping it out
 * destroys the notes editor, which can still hold focus; the blur then writes
 * editor state from inside Svelte's flush and the write is rejected.
 */
async function loadOverview({ quiet = false }: { quiet?: boolean } = {}) {
  clearOverviewAutosave();
  if (!selectedLanguage) {
    overviewEntity = null;
    overviewLoading = false;
    return;
  }
  const token = ++overviewRequest;
  if (!quiet) {
    overviewLoading = true;
    overviewEntity = null;
    pendingVerification = null;
    overviewDirty = false;
  }
  overviewError = "";
  try {
    const [entity, fieldRecords] = await Promise.all([
      context.entities.get(selectedLanguage.id),
      context.fields.listRecords(selectedLanguage.id),
    ]);
    if (cancelled || token !== overviewRequest) return;
    if (quiet) {
      notesEditor?.flushPendingChanges();
      if (overviewDirty || overviewSaving) return;
    }
    if (!entity) throw new Error($pluginText("This language is no longer available."));
    const values = Object.fromEntries(fieldRecords.map((record) => [record.key, record.value]));
    for (const definition of overviewFieldDefinitions) {
      if (!(definition.key in values)) values[definition.key] = "";
    }
    const document = entity.documents.find((item) => item.format === "markdown") ?? entity.documents[0];
    overviewEntity = entity;
    overviewName = entity.name;
    overviewFields = values;
    overviewSavedFields = { ...values };
    overviewFieldRevisions = Object.fromEntries(fieldRecords.map((record) => [record.key, record.revision]));
    overviewDocument = document?.body ?? "";
    overviewSavedDocument = overviewDocument;
    overviewDocumentRevision = document?.revision ?? "";
    overviewDirty = false;
    overviewLoading = false;
    overviewError = "";
  } catch (cause) {
    if (cancelled || token !== overviewRequest) return;
    overviewLoading = false;
    overviewError = cause instanceof Error ? cause.message : String(cause);
  }
}

// Only an ambiguous reply needs readback. Advance baselines if the whole
// submitted draft is present. Never replace controls or rebase a partial match.
async function reconcileOverview(entityId: EntityRecord["id"]) {
  const draft = pendingVerification;
  if (!draft) return;
  const [entity, records] = await Promise.all([context.entities.get(entityId), context.fields.listRecords(entityId)]);
  if (cancelled || selectedLanguage?.id !== entityId || pendingVerification !== draft) return;
  if (!entity) throw new Error($pluginText("This language is no longer available."));
  const document = entity.documents.find((item) => item.format === "markdown") ?? entity.documents[0];
  const fields = new Map(records.map((record) => [record.key, record]));
  if (
    entity.name === draft.name &&
    (document?.body ?? "") === draft.document &&
    overviewFieldDefinitions.every(
      ({ key }) => JSON.stringify(fields.get(key)?.value ?? "") === JSON.stringify(draft.fields[key] ?? ""),
    )
  ) {
    overviewEntity = entity;
    overviewSavedFields = draft.fields;
    overviewFieldRevisions = Object.fromEntries(records.map((record) => [record.key, record.revision]));
    overviewSavedDocument = draft.document;
    overviewDocumentRevision = document?.revision ?? "";
  }
  pendingVerification = null;
}

async function saveOverview(): Promise<boolean> {
  if (!selectedLanguage || !overviewEntity || overviewSaving || overviewDeleting) return false;
  notesEditor?.flushPendingChanges();
  clearOverviewAutosave();
  const entityId = overviewEntity.id;
  const current = () => !cancelled && selectedLanguage?.id === entityId && overviewEntity?.id === entityId;
  overviewSaving = true;
  overviewError = "";
  try {
    if (!context.entities.saveEntry) throw new Error($pluginText("This host cannot save language details atomically."));
    if (pendingVerification) await reconcileOverview(entityId);
    if (!current()) return false;
    const name = overviewName.trim();
    if (!name) throw new Error($pluginText("Language name is required."));
    const draft = { name, fields: { ...overviewFields }, document: overviewDocument };
    const fields = overviewFieldDefinitions
      .filter(({ key }) => JSON.stringify(draft.fields[key] ?? "") !== JSON.stringify(overviewSavedFields[key] ?? ""))
      .map(({ key }) => ({
        entityId,
        namespace: "language",
        key,
        value: draft.fields[key] ?? "",
        expectedRevision: overviewFieldRevisions[key] ?? "",
      }));
    const document =
      draft.document === overviewSavedDocument
        ? undefined
        : { entityId, body: draft.document, format: "markdown", expectedRevision: overviewDocumentRevision };
    if (name !== overviewEntity.name || document || fields.length) {
      pendingVerification = draft;
      const saved = await context.entities.saveEntry(
        { id: entityId, name, expectedRevision: overviewEntity.revision, fields, document },
        crypto.randomUUID(),
      );
      if (!current() || pendingVerification !== draft) return false;
      overviewEntity = { ...overviewEntity, name, revision: saved.entity_revision };
      overviewSavedFields = draft.fields;
      fields.forEach(({ key }, index) => (overviewFieldRevisions[key] = saved.field_revisions[index]));
      if (document) {
        overviewSavedDocument = draft.document;
        overviewDocumentRevision = saved.document_revision;
      }
      pendingVerification = null;
    }
    onLanguageChanged({ ...selectedLanguage, name, revision: overviewEntity.revision });
  } catch (cause) {
    if (current()) overviewError = cause instanceof Error ? cause.message : String(cause);
  } finally {
    overviewSaving = false;
    if (current()) {
      notesEditor?.flushPendingChanges();
      syncOverviewDirty();
      if (overviewDirty && !overviewError) scheduleOverviewAutosave();
    }
  }
  return current() && !overviewDirty && !overviewError;
}

async function archiveOverviewLanguage() {
  if (!selectedLanguage || !overviewEntity || overviewDeleting) return;
  const name = selectedLanguage.name;
  const dirtyNote = overviewDirty ? $pluginText("Unsaved language details will be discarded.") : undefined;
  const archive = archiveConfirmOptions(name, { dirtyNote, copy: $messages.inspector });
  if (!(await confirm(archive.title, archive.message, { confirmLabel: archive.confirmLabel, danger: archive.danger })))
    return;
  clearOverviewAutosave();
  overviewDeleting = true;
  overviewError = "";
  try {
    await context.entities.delete(overviewEntity.id, {
      expectedRevision: overviewEntity.revision,
      requestId: crypto.randomUUID(),
    });
    overviewDeleting = false;
    overviewEntity = null;
    overviewDirty = false;
    pendingVerification = null;
    onLanguageArchived(selectedLanguage.id);
  } catch (cause) {
    overviewDeleting = false;
    overviewError = cause instanceof Error ? cause.message : String(cause);
  }
}

function fieldValue(definition: FieldDefinition) {
  const value = overviewFields[definition.key];
  return Array.isArray(value) ? value.join("\n") : String(value ?? "");
}

let status = $derived.by(() => {
  if (!selectedLanguage) return { state: null, text: "Select a language" };
  if (overviewLoading || !overviewEntity) return { state: null, text: "Loading language details…" };
  const hasError = Boolean(overviewError);
  return {
    state: hasError ? "error" : overviewDeleting || overviewSaving ? "saving" : overviewDirty ? "dirty" : "saved",
    text: hasError
      ? "Changes need attention"
      : overviewDeleting
        ? MUTATION_STATUS.working
        : overviewSaving
          ? MUTATION_STATUS.saving
          : overviewDirty
            ? "Changes save automatically"
            : MUTATION_STATUS.saved,
  };
});
</script>

<div class="language-toolbar">
  <div class="language-toolbar-title">
    <h2>{$pluginText("Overview")}</h2>
  </div>
  <div class="language-toolbar-actions">
    {#if selectedLanguage && (overviewDirty || overviewError)}
      <button
        type="button"
        class="language-button secondary"
        disabled={overviewSaving || overviewDeleting}
        onclick={() => void saveOverview()}>{overviewError ? $pluginText("Try saving again") : $pluginText("Save now")}</button>
    {/if}
    <span class="language-overview-status" role="status" aria-live="polite" data-state={status.state}
      >{$pluginText(status.text)}</span>
  </div>
</div>
{#if !selectedLanguage}
  <div class="language-empty-card">
    <p class="language-empty" role="status">{$pluginText("Select a language, or create one from the list.")}</p>
  </div>
{:else if overviewLoading || !overviewEntity}
  <p class="language-empty language-loading" role="status" aria-live="polite">{$pluginText("Loading language details…")}</p>
{:else}
  <form class="language-overview" onsubmit={(event) => event.preventDefault()}>
    <section class="language-overview-identity">
      <div class="language-overview-identity-header">
        <div>
          <h3>{$pluginText("Language identity")}</h3>
          <p>{$pluginText("Keep the name and short identity details close while you build the language.")}</p>
        </div>
        <button
          type="button"
          class="language-button secondary language-danger language-overview-archive-btn"
          disabled={overviewSaving || overviewDeleting}
          onclick={archiveOverviewLanguage}>{$pluginText(archivePendingLabel(overviewDeleting))}</button>
      </div>
      <label class="language-field">
        <span>{$pluginText("Language name")}</span>
        <input
          name="overviewName"
          autocomplete="off"
          value={overviewName}
          oninput={(event) => onOverviewNameInput(event.currentTarget.value)} />
      </label>
    </section>

    <section class="language-overview-section">
      <div class="language-overview-section-header">
        <div>
          <h3>{$pluginText("Properties")}</h3>
          <p>{$pluginText("A few useful anchors for how this language belongs in the world.")}</p>
        </div>
      </div>
      <div class="language-overview-fields">
        {#each overviewFieldDefinitions as definition (definition.key)}
          <label class="language-field">
            <span>{$pluginText(definition.label)}</span>
            {#if definition.multiple}
              <textarea
                name={`overview-${definition.key}`}
                rows={2}
                placeholder={$pluginText(FIELD_HINTS[definition.key] ?? "")}
                value={fieldValue(definition)}
                oninput={(event) => onOverviewFieldInput(definition, event.currentTarget.value)}></textarea>
            {:else}
              <input
                name={`overview-${definition.key}`}
                placeholder={$pluginText(FIELD_HINTS[definition.key] ?? "")}
                value={fieldValue(definition)}
                oninput={(event) => onOverviewFieldInput(definition, event.currentTarget.value)} />
            {/if}
          </label>
        {/each}
      </div>
    </section>

    <section class="language-overview-section">
      <div class="language-overview-section-header">
        <div>
          <h3>{$pluginText("Canonical notes")}</h3>
          <p>{$pluginText("Describe what makes this language itself. These notes stay with the language as the projection grows.")}</p>
        </div>
      </div>
      <div class="language-overview-editor">
        <RichTextEditor
          bind:this={notesEditor}
          value={overviewDocument}
          onChange={onOverviewDocumentInput}
          entityId={selectedLanguage?.id ?? null}
          defaultNamespace="language" />
      </div>
    </section>

    {#if overviewError}
      <p class="language-status error" role="alert">{overviewError}</p>
    {/if}
  </form>
{/if}

<style>
.language-overview-status {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 32px;
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  font-size: 12px;
  font-weight: 600;
  white-space: nowrap;
}
.language-overview-status::before {
  content: "";
  width: 7px;
  height: 7px;
  flex: 0 0 7px;
  border-radius: 50%;
  background: currentColor;
}
.language-overview-status[data-state="saved"] {
  border-color: var(--theme-success-border, #c6d8cb);
  background: var(--theme-success-bg, #eef3ef);
  color: var(--accent-dark);
}
.language-overview-status[data-state="saving"] {
  border-color: var(--theme-warning-border, #d8c3a5);
  color: var(--accent-dark);
}
.language-overview-status[data-state="saving"]::before {
  animation: language-pulse 1.2s ease-in-out infinite;
}
.language-overview-status[data-state="error"] {
  border-color: var(--theme-danger-border, #e2b7af);
  background: var(--theme-danger-bg, #fff5f2);
  color: var(--danger);
}
.language-overview {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 16px;
  margin-top: 18px;
  min-width: 0;
  min-height: 0;
}
.language-overview-identity {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface-muted);
}
.language-overview-identity-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.language-overview-identity-header h3 {
  font-size: 20px;
  margin: 0;
}
.language-overview-identity-header p {
  margin: 6px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
}
.language-overview-archive-btn {
  flex-shrink: 0;
}
.language-overview-section {
  display: flex;
  flex-direction: column;
  gap: 16px;
  padding: 20px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.language-overview-section-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.language-overview-section-header h3 {
  font-size: 17px;
  margin: 0;
}
.language-overview-section-header p {
  margin: 6px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
}
.language-overview-fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}
.language-overview-editor {
  min-height: 16rem;
}
.language-empty,
.language-status {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.6;
}
.language-status.error {
  color: var(--danger);
}
.language-loading {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--ink-soft);
}
.language-loading::before {
  content: "";
  width: 11px;
  height: 11px;
  flex: 0 0 11px;
  border: 2px solid var(--line);
  border-top-color: var(--accent);
  border-radius: 50%;
  animation: language-spin 0.75s linear infinite;
}
@keyframes language-spin {
  to {
    transform: rotate(360deg);
  }
}
@keyframes language-pulse {
  50% {
    opacity: 0.35;
  }
}
@media (prefers-reduced-motion: reduce) {
  .language-loading::before {
    animation: none;
  }
}
.language-empty-card {
  display: grid;
  gap: 12px;
  justify-items: start;
  margin: 18px 0;
  padding: 20px;
  border: 1px dashed var(--line);
  border-radius: 12px;
  background: var(--surface-muted);
}
.language-danger {
  border-color: var(--danger) !important;
  color: var(--danger) !important;
  background: transparent;
}
@media (max-width: 760px) {
  .language-overview-identity-header {
    flex-direction: column;
    gap: 12px;
  }
  .language-overview-archive-btn {
    width: 100%;
  }
  .language-overview-fields {
    grid-template-columns: 1fr;
  }
}
</style>
