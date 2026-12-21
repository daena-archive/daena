<script lang="ts">
import ImportReviewList from "./ImportReviewList.svelte";
import ImportReport from "./ImportReport.svelte";
import { reviewRows, reviewLookup, type BulkChange } from "./externalImportReview";
import { onMount, tick } from "svelte";
import { listen } from "@tauri-apps/api/event";
import { FileText, FolderOpen, X, AlertTriangle, CircleCheck, LoaderCircle } from "@lucide/svelte";
import {
  EXTERNAL_IMPORT_PROGRESS_EVENT,
  project,
  type ExternalImporterDescriptor,
  type ExternalImportAnalysisStatus,
  type ExternalImportCommitReport,
  type ImportReviewIndex,
  type ImportValidationIssue,
  type ExternalImportPageItem,
  type ExternalImportValidationSummary,
  type Entity,
  type ImportCandidatePlan,
  type ImportMappingDecision,
  type ImportMappingOverrides,
  type ImportObjectDecision,
  type ProjectModuleManifest,
  type StagedObject,
} from "$lib/project/client";
import {
  buildExternalImportMappingCatalog,
  importFolderFor,
  relationshipFits,
  type ImportFieldChoice,
} from "$lib/externalImport";
import {
  importCount,
  displayError,
  previewValue,
  relationshipSources,
  stagedDocumentFormat,
} from "$lib/externalImportDisplay";

let {
  modules,
  entities,
  onCommitted,
  onClose,
}: {
  modules: ProjectModuleManifest[];
  entities: Entity[];
  onCommitted: (report: ExternalImportCommitReport) => Promise<void>;
  onClose: () => void;
} = $props();

let dialogElement = $state<HTMLDivElement | null>(null);
let importers = $state<ExternalImporterDescriptor[]>([]);
let importerKey = $state("");
let sourceKind = $state<"file" | "folder">("folder");
let sourceName = $state("");
let status = $state<ExternalImportAnalysisStatus | null>(null);
let inspector = $state<HTMLElement>();
let reviewList = $state<ImportReviewList>();
let index = $state.raw<ImportReviewIndex | null>(null);
let selectedOffset = $state(-1);
let inspectedItem = $state.raw<ExternalImportPageItem | null>(null);
let previewRequest = 0;
let targetSearch = $state("");
let issueOffset = $state(0);
const issuePageSize = 20;
let plan = $state.raw<ImportCandidatePlan | null>(null);
let mappings = $state<ImportMappingOverrides>({ global: {}, categories: {}, folders: {}, items: {} });
let decisions = $state<Record<string, ImportObjectDecision>>({});
let validation = $state.raw<ExternalImportValidationSummary | null>(null);
let report = $state.raw<ExternalImportCommitReport | null>(null);
let acknowledgeWarnings = $state(false);
let confirmCommit = $state(false);
let commitRequestId = $state("");
let validating = $state(false);
let committing = $state(false);
let mappingScope = $state<"global" | "category" | "folder" | "item">("global");
let mappingCategory = $state("");
let busy = $state(false);
let previewLoading = $state(false);
let planLoading = $state(false);
let error = $state("");
let planRequest = 0;
let validationVersion = 0;
let planTimer: number | null = null;
let pollTimer: number | null = null;
let unlistenProgress: (() => void) | null = null;
let lastFocused: Element | null = null;

const catalog = $derived(buildExternalImportMappingCatalog(modules));
const rows = $derived(plan && index ? reviewRows(plan, index, decisions) : []);
const lookup = $derived(reviewLookup(rows));
const typeNames = $derived(new Map(catalog.entityTypes.map((choice) => [choice.id, choice.label])));
const liveEntities = $derived(entities.filter((entity) => !entity.deleted));
const entityById = $derived(new Map(liveEntities.map((entity) => [entity.id, entity])));
const targetMatches = $derived(
  liveEntities.filter((entity) =>
    [entity.name, entity.entity_type ?? "", entity.id].some((value) =>
      value.toLowerCase().includes(targetSearch.trim().toLowerCase()),
    ),
  ),
);
const counts = $derived.by(() => {
  const result = { create: 0, map_to_existing: 0, skip: 0, needsType: 0, duplicates: 0, pending: 0 };
  for (const row of rows) {
    if (!row.objectId || !row.action) continue;
    if (!row.duplicates?.length || row.explicit) result[row.action]++;
    if (row.needsType) result.needsType++;
    if (row.duplicates?.length && !row.explicit) result.duplicates++;
    if (row.missingTarget) result.pending++;
  }
  return result;
});
const phase = $derived(
  report
    ? "Import complete"
    : confirmCommit
      ? "Confirm import"
      : status?.state === "ready"
        ? "Review and map"
        : !status
          ? "Choose source"
          : status.state === "failed"
            ? "Analysis failed"
            : status.state === "cancelled"
              ? "Analysis cancelled"
              : "Analyzing source",
);
const issuePage = $derived(validation?.issues.slice(issueOffset, issueOffset + issuePageSize) ?? []);
function entityName(id: string) {
  const entity = entityById.get(id);
  return entity
    ? entity.name + (entity.entity_type ? " · " + (typeNames.get(entity.entity_type) ?? entity.entity_type) : "")
    : id;
}
function applyBulk(ids: string[], change: BulkChange) {
  if (committing || !ids.length) return;
  if (change.action === "type") {
    const items = { ...mappings.items };
    for (const id of ids) items[id] = { ...items[id], entityType: change.entityType };
    mappings = { ...mappings, items };
    schedulePlanRefresh();
  } else {
    const next = { ...decisions };
    for (const id of ids) {
      if (change.action === "default") delete next[id];
      else next[id] = { kind: change.action };
    }
    decisions = next;
  }
  invalidateValidation();
}
function inspectIssue(issue: ImportValidationIssue) {
  const row = lookup.locate(issue);
  if (!row) return;
  confirmCommit = false;
  acknowledgeWarnings = false;
  reviewList?.reveal(row.offset);
  void inspect(row.offset, true);
}

const importerKeyOf = (importer: ExternalImporterDescriptor) => `${importer.pluginId ?? ""}:${importer.id}`;
const activeImporter = () => importers.find((importer) => importerKeyOf(importer) === importerKey) ?? null;
const importerSupports = (kind: "file" | "folder") => activeImporter()?.sourceKinds.includes(kind) ?? false;
const selectedObject = (): StagedObject | null => {
  const item = inspectedItem;
  return item?.kind === "object" ? item.value : null;
};
const selectedFolder = () => (selectedObject() ? importFolderFor(selectedObject()!.source_path) : "");
const selectedCategories = () => selectedObject()?.tags ?? [];

function normalizeSourceKind() {
  const importer = activeImporter();
  if (!importer || importer.sourceKinds.includes(sourceKind)) return;
  sourceKind = importer.sourceKinds.includes("folder") ? "folder" : "file";
}

function setInspector(item: ExternalImportPageItem) {
  inspectedItem = item;
  targetSearch = "";
  if (inspector) inspector.scrollTop = 0;
  if (mappingScope === "folder" && (item?.kind !== "object" || importFolderFor(item.value.source_path) === "")) {
    mappingScope = "global";
  }
  if (item?.kind === "object") {
    if (!item.value.tags?.includes(mappingCategory)) mappingCategory = item.value.tags?.[0] ?? "";
    if (mappingScope === "category" && !mappingCategory) mappingScope = "global";
  } else if (mappingScope === "category") {
    mappingScope = "global";
  }
}

function currentDecision(): ImportMappingDecision {
  const object = selectedObject();
  if (mappingScope === "item" && object) return mappings.items?.[object.id] ?? {};
  if (mappingScope === "category" && mappingCategory) return mappings.categories?.[mappingCategory] ?? {};
  const folder = selectedFolder();
  if (mappingScope === "folder" && folder) return mappings.folders?.[folder] ?? {};
  return mappings.global ?? {};
}

function invalidateValidation() {
  validationVersion += 1;
  issueOffset = 0;
  validation = null;
  acknowledgeWarnings = false;
  confirmCommit = false;
  commitRequestId = "";
}

function objectDecision(object: StagedObject): ImportObjectDecision {
  return decisions[object.id] ?? { kind: "create" };
}

function existingTargetId(object: StagedObject): string {
  const decision = objectDecision(object);
  return decision.kind === "map_to_existing" ? decision.entity_id : "";
}

function setObjectAction(object: StagedObject, kind: ImportObjectDecision["kind"] | "") {
  if (!kind) {
    // Default creation still requires a decision if the source is a duplicate.
    delete decisions[object.id];
    invalidateValidation();
    return;
  }
  let decision: ImportObjectDecision;
  if (kind === "map_to_existing") {
    targetSearch = "";
    // Mapping changes an existing project entity. Require an explicit target.
    decision = { kind, entity_id: "", expected_revision: "" };
  } else {
    decision = { kind };
  }
  decisions = { ...decisions, [object.id]: decision };
  invalidateValidation();
}

function setExistingTarget(object: StagedObject, entityId: string) {
  const target = entityById.get(entityId);
  if (!target) return;
  decisions = {
    ...decisions,
    [object.id]: {
      kind: "map_to_existing",
      entity_id: target.id,
      expected_revision: target.revision,
    },
  };
  invalidateValidation();
}

function replaceCurrentDecision(decision: ImportMappingDecision) {
  const object = selectedObject();
  const folder = selectedFolder();
  if (mappingScope === "item" && object) {
    mappings = { ...mappings, items: { ...(mappings.items ?? {}), [object.id]: decision } };
  } else if (mappingScope === "category" && mappingCategory) {
    mappings = {
      ...mappings,
      categories: { ...(mappings.categories ?? {}), [mappingCategory]: decision },
    };
  } else if (mappingScope === "folder" && folder) {
    mappings = { ...mappings, folders: { ...(mappings.folders ?? {}), [folder]: decision } };
  } else {
    mappings = { ...mappings, global: decision };
  }
  invalidateValidation();
  schedulePlanRefresh();
}

function setEntityType(entityType: string) {
  replaceCurrentDecision({ ...currentDecision(), entityType: entityType || null });
}

function setFieldMapping(sourceKey: string, target: string, relationship = false) {
  const decision = currentDecision();
  const property = relationship ? "relationshipMappings" : "fieldMappings";
  const next = { ...(decision[property] ?? {}) };
  if (target) next[sourceKey] = target;
  else delete next[sourceKey];
  replaceCurrentDecision({ ...decision, [property]: next });
}

function effectiveEntityType(object: StagedObject | null): string {
  if (!object) return "";
  return lookup.objects.get(object.id)?.entityType ?? "";
}

function endpointType(id: string) {
  const decision = decisions[id];
  return decision?.kind === "map_to_existing"
    ? entityById.get(decision.entity_id)?.entity_type
    : lookup.objects.get(id)?.entityType;
}

function relationshipsFor(object: StagedObject, kind: string) {
  const targets = (object.links ?? [])
    .filter((link) => link.kind === kind && link.resolution === "resolved")
    .flatMap(({ resolved_object_id: id }) => (id && decisions[id]?.kind !== "skip" ? [endpointType(id)] : []));
  const from = endpointType(object.id);
  return targets.length
    ? catalog.relationships.filter((choice) => relationshipFits(choice.definition, from, targets))
    : [];
}

function fieldsForEntity(entityType: string): ImportFieldChoice[] {
  return catalog.fields.filter((choice) => {
    const scopes = choice.definition.entityTypes ?? [];
    return scopes.length === 0 || scopes.includes(entityType);
  });
}

function schedulePlanRefresh() {
  ++planRequest;
  planLoading = true;
  if (planTimer !== null) window.clearTimeout(planTimer);
  planTimer = window.setTimeout(() => void refreshPlan(), 180);
}

async function refreshPlan() {
  if (status?.state !== "ready" || report || committing) return;
  const request = ++planRequest;
  planLoading = true;
  try {
    const next = await project.externalImportCandidatePlan(status.sessionId, catalog.fingerprint, mappings, !index);
    if (request !== planRequest) return;
    if (next.review) index = next.review;
    if (!index) throw new Error("Could not load the review index. Try preparing the preview again.");
    plan = next;
  } catch (cause) {
    if (request === planRequest) error = displayError(cause);
  } finally {
    if (request === planRequest) planLoading = false;
  }
}

async function validatePlan() {
  if (status?.state !== "ready" || validating || committing || counts.pending || !index) return;
  invalidateValidation();
  const version = validationVersion;
  validating = true;
  error = "";
  try {
    const result = await project.externalImportValidate(status.sessionId, mappings, decisions);
    if (version !== validationVersion) return;
    validation = result;
    commitRequestId = result.validationId ? crypto.randomUUID() : "";
  } catch (cause) {
    if (version === validationVersion) error = displayError(cause);
  } finally {
    validating = false;
  }
}

async function commitPlan() {
  if (
    !status ||
    !validation?.validationId ||
    !confirmCommit ||
    validating ||
    committing ||
    (validation.warningCount > 0 && !acknowledgeWarnings)
  )
    return;
  committing = true;
  error = "";
  try {
    report = await project.externalImportCommit(
      status.sessionId,
      validation.validationId,
      acknowledgeWarnings,
      commitRequestId,
    );
    resetPreview();
    await onCommitted(report);
  } catch (cause) {
    error = displayError(cause);
  } finally {
    committing = false;
  }
}

async function inspect(offset: number, focus = false) {
  if (status?.state !== "ready" || committing || report) return;
  const request = ++previewRequest;
  selectedOffset = offset;
  inspectedItem = null;
  previewLoading = true;
  error = "";
  try {
    const page = await project.externalImportAnalysisPage(status.sessionId, offset, 1);
    if (request !== previewRequest) return;
    const item = page.items[0];
    if (!item) throw new Error("This preview item is unavailable.");
    setInspector(item);
    if (focus) {
      await tick();
      inspector?.focus();
    }
  } catch (cause) {
    if (request === previewRequest) error = displayError(cause);
  } finally {
    if (request === previewRequest) previewLoading = false;
  }
}

function resetPreview() {
  ++planRequest;
  ++previewRequest;
  if (planTimer !== null) window.clearTimeout(planTimer);
  planLoading = false;
  previewLoading = false;
  selectedOffset = -1;
  inspectedItem = null;
  plan = null;
  index = null;
  mappingScope = "global";
  mappingCategory = "";
  targetSearch = "";
  invalidateValidation();
}
async function preparePreview() {
  if (planLoading || index || report || committing) return;
  error = "";
  await refreshPlan();
  if (rows.length && selectedOffset < 0) await inspect(0);
}

function applyStatus(next: ExternalImportAnalysisStatus) {
  if (report || committing) return;
  if (
    status &&
    (next.sessionId !== status.sessionId ||
      next.sequence < status.sequence ||
      (status.state === "cancelled" && next.state !== "cancelled") ||
      (status.state === "ready" && ["queued", "analyzing"].includes(next.state)))
  )
    return;
  status = next;
  if (next.state === "ready") void preparePreview();
  if (next.state === "failed") error = next.error ? displayError(next.error) : "Analysis failed.";
}

async function pollStatus() {
  if (!status || !["queued", "analyzing"].includes(status.state)) return;
  try {
    const next = await project.externalImportAnalysisStatus(status.sessionId);
    if (status?.sessionId === next.sessionId) applyStatus(next);
  } catch (cause) {
    if (status && ["queued", "analyzing"].includes(status.state)) error = displayError(cause);
  }
}

async function chooseAndAnalyze() {
  const importer = activeImporter();
  if (!importer || !importer.sourceKinds.includes(sourceKind)) return;
  busy = true;
  error = "";
  resetPreview();
  mappings = { global: {}, categories: {}, folders: {}, items: {} };
  decisions = {};
  report = null;
  try {
    const source = await project.externalImportSelectSource(
      sourceKind,
      sourceKind === "file" ? importer.extensions : undefined,
    );
    if (!source) return;
    sourceName = source.displayName;
    applyStatus(
      await project.externalImportAnalyzeBegin(source.sourceHandle, importer.id, undefined, importer.pluginId),
    );
  } catch (cause) {
    error = displayError(cause);
  } finally {
    busy = false;
  }
}

async function cancelAnalysis() {
  if (!status) return;
  busy = true;
  try {
    applyStatus(await project.externalImportAnalysisCancel(status.sessionId));
    error = "";
    resetPreview();
  } catch (cause) {
    error = displayError(cause);
  } finally {
    busy = false;
  }
}

async function startOver() {
  if (status && !report && !["cancelled", "failed"].includes(status.state)) {
    await cancelAnalysis();
    if (status.state !== "cancelled") return;
  }
  status = null;
  sourceName = "";
  resetPreview();
  decisions = {};
  report = null;
  error = "";
}

async function closeDialog() {
  if (committing || busy) return;
  if (!report && status && !["cancelled", "failed"].includes(status.state)) {
    try {
      await project.externalImportAnalysisCancel(status.sessionId);
    } catch {}
  }
  onClose();
}

function focusableElements(): HTMLElement[] {
  return Array.from(
    dialogElement?.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ) ?? [],
  ).filter((element) => !element.closest("[hidden], [inert]"));
}

onMount(() => {
  let disposed = false;
  lastFocused = document.activeElement;
  void tick().then(() => focusableElements()[0]?.focus());
  void project
    .externalImporters()
    .then((available) => {
      if (disposed) return;
      importers = available;
      importerKey = available[0] ? `${available[0].pluginId ?? ""}:${available[0].id}` : "";
      normalizeSourceKind();
    })
    .catch((cause) => (error = displayError(cause)));
  void listen<ExternalImportAnalysisStatus>(EXTERNAL_IMPORT_PROGRESS_EVENT, (event) => {
    if (!disposed && status && event.payload.sessionId === status.sessionId) {
      applyStatus(event.payload);
    }
  }).then((unlisten) => {
    if (disposed) unlisten();
    else unlistenProgress = unlisten;
  });
  pollTimer = window.setInterval(() => void pollStatus(), 800);
  const handleKeydown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      void closeDialog();
      return;
    }
    if (event.key !== "Tab") return;
    const focusable = focusableElements();
    if (focusable.length === 0) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };
  window.addEventListener("keydown", handleKeydown, true);
  return () => {
    disposed = true;
    ++previewRequest;
    ++planRequest;
    unlistenProgress?.();
    if (pollTimer !== null) window.clearInterval(pollTimer);
    if (planTimer !== null) window.clearTimeout(planTimer);
    window.removeEventListener("keydown", handleKeydown, true);
    if (lastFocused instanceof HTMLElement && lastFocused.isConnected) lastFocused.focus();
  };
});
</script>

<div class="import-backdrop" role="presentation" onclick={() => void closeDialog()}>
  <div
    bind:this={dialogElement}
    class="import-dialog"
    class:wide={status?.state === "ready"}
    role="dialog"
    aria-modal="true"
    aria-labelledby="external-import-title"
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => event.stopPropagation()}>
    <header class="import-header">
      <div>
        <span class="kicker">PROJECT IMPORT{sourceName ? "  /  " + sourceName : ""}</span>
        <h2 id="external-import-title">{phase}</h2>
        {#if !status}<p>
            Choose an importer and a source. You can review everything before it changes your project.
          </p>{/if}
      </div>
      {#if status?.result && !report}
        {@const stats = status.result.summary}
        <small class="source-stats">
          {importCount(stats.folder_count, "folder")} · {importCount(stats.warning_count, "warning")} · {importCount(
            stats.error_count,
            "error",
          )}</small>
      {/if}
      <button
        class="icon-button"
        type="button"
        disabled={busy || committing}
        aria-label="Close import"
        onclick={() => void closeDialog()}>
        <X size={17} strokeWidth={1.8} />
      </button>
    </header>

    {#if error}<p class="message error-message" role="alert">{error}</p>{/if}

    {#if !status}
      <section class="source-step" aria-label="Choose import source">
        <label>
          <span>Importer</span>
          <select bind:value={importerKey} disabled={busy || importers.length === 0} onchange={normalizeSourceKind}>
            {#each importers as importer (importerKeyOf(importer))}
              <option value={importerKeyOf(importer)}>{importer.name}</option>
            {/each}
          </select>
          {#if activeImporter()}<small>{activeImporter()!.description}</small>{/if}
        </label>
        <fieldset>
          <legend>Source</legend>
          <div class="source-kinds">
            <label class:active={sourceKind === "folder" && importerSupports("folder")}>
              <input type="radio" bind:group={sourceKind} value="folder" disabled={!importerSupports("folder")} />
              <FolderOpen size={19} strokeWidth={1.7} /><span
                ><strong>Folder</strong><small>Include supported files in subfolders</small></span>
            </label>
            <label class:active={sourceKind === "file" && importerSupports("file")}>
              <input type="radio" bind:group={sourceKind} value="file" disabled={!importerSupports("file")} />
              <FileText size={19} strokeWidth={1.7} /><span
                ><strong>Single file</strong><small
                  >{activeImporter()
                    ?.extensions.map((ext) => "." + ext)
                    .join(", ") || "Choose a supported file"}</small
                ></span>
            </label>
          </div>
        </fieldset>
        <button
          class="primary-button"
          type="button"
          disabled={busy || !activeImporter() || !importerSupports(sourceKind)}
          onclick={chooseAndAnalyze}>
          {busy ? "Opening…" : `Choose ${sourceKind}`}
        </button>
      </section>
    {:else if status.state === "queued" || status.state === "analyzing"}
      <section class="analysis-step" aria-live="polite" aria-busy="true">
        <LoaderCircle class="spinner" size={28} strokeWidth={1.7} />
        <div>
          <h3>{status.state === "queued" ? "Waiting to start" : "Reading " + sourceName}</h3>
          <p>Building a preview. Cancelling discards this analysis and leaves the project unchanged.</p>
        </div>
        <div class="progress-grid">
          <div><strong>{status.processedEntries}</strong><span>Entries inspected</span></div>
          <div><strong>{status.stagedObjectCount}</strong><span>Documents staged</span></div>
          <div><strong>{status.unsupportedCount}</strong><span>Unsupported</span></div>
          <div><strong>{Math.round(status.sourceBytes / 1024).toLocaleString()}</strong><span>KB read</span></div>
        </div>
        {#if status.currentSourcePath}<p class="current-path">{status.currentSourcePath}</p>{/if}
        <button class="secondary-button" type="button" disabled={busy} onclick={cancelAnalysis}
          >{busy ? "Cancelling…" : "Cancel analysis"}</button>
      </section>
    {:else if status.state === "cancelled" || status.state === "failed"}
      <section class="empty-step">
        <AlertTriangle size={28} strokeWidth={1.6} />
        <h3>{status.state === "cancelled" ? "Analysis cancelled" : "Could not analyze this source"}</h3>
        <p>No project content was changed.</p>
        <button class="primary-button" type="button" onclick={startOver}>Choose another source</button>
      </section>
    {:else if report}
      <ImportReport {report} {entityName} />
    {:else if status.result}
      {@const summary = status.result.summary}
      <div class="preview-shell" class:confirming={confirmCommit}>
        <section class="summary-row" aria-label="Analysis summary">
          <div><strong>{summary.document_count}</strong><span>Documents</span></div>
          <div><strong>{summary.asset_count}</strong><span>Attachments</span></div>
          <div><strong>{summary.unsupported_count}</strong><span>Unsupported</span></div>
          <div class:needs-attention={summary.unresolved_link_count > 0}>
            <strong>{summary.unresolved_link_count} / {summary.link_count}</strong><span>Unresolved links</span>
          </div>
          <div class:needs-attention={counts.duplicates > 0}>
            <strong>{index ? counts.duplicates : "—"}</strong><span>Open duplicates</span>
          </div>
          <div class:needs-attention={counts.needsType > 0}>
            <strong>{index && !planLoading ? counts.needsType : "—"}</strong><span>Needs a type</span>
          </div>
        </section>
        {#if !catalog.entityTypes.length}
          <p class="message error-message">Enable a module that provides entity types to create new entities.</p>
        {/if}
        {#if plan?.issues.length}<div class="message warning-message" role="status">
            <AlertTriangle size={15} /><span>{plan.issues[0].message}</span>
          </div>{/if}
        {#if validation}
          <section class:invalid={validation.errorCount > 0} class="validation-panel" aria-live="polite">
            <div>
              <strong
                >{validation.errorCount
                  ? validation.errorCount + " blocking " + (validation.errorCount === 1 ? "issue" : "issues")
                  : confirmCommit
                    ? "Apply these changes together?"
                    : "Plan validated"}</strong>
              {#if !validation.errorCount}
                <span
                  >{validation.createCount} create · {validation.mapCount} map to existing · {validation.skipCount} skip ·
                  {importCount(
                    validation.assetCount,
                    "attachment",
                  )}{#if validation.reusedAssetCount}{" added · "}{validation.reusedAssetCount} reused{/if} · {importCount(
                    validation.relationshipCount,
                    "relationship",
                  )} · {importCount(validation.warningCount, "warning")}</span>
              {/if}
            </div>
            {#if validation.issues.length}
              {#key issueOffset}
                <ul aria-label="Validation issues">
                  {#each issuePage as issue}
                    {@const target = lookup.locate(issue)}
                    <li class={issue.severity}>
                      {#if target}<button type="button" disabled={committing} onclick={() => inspectIssue(issue)}
                          >{target.path || target.title}</button>
                      {:else if issue.sourcePath}<strong>{issue.sourcePath}</strong>{/if}
                      <span title={issue.code}>{issue.message}</span>
                      {#if issue.existingEntityId}<strong> · {entityName(issue.existingEntityId)}</strong>{/if}
                    </li>
                  {/each}
                </ul>
              {/key}
              {#if validation.issues.length > issuePageSize}
                <div class="issue-pages">
                  <button type="button" disabled={!issueOffset} onclick={() => (issueOffset -= issuePageSize)}
                    >Previous issues</button>
                  <span>{issueOffset + 1}–{issueOffset + issuePage.length} of {validation.issues.length}</span>
                  <button
                    type="button"
                    disabled={issueOffset + issuePageSize >= validation.issues.length}
                    onclick={() => (issueOffset += issuePageSize)}>Next issues</button>
                </div>
              {/if}
            {/if}
            {#if confirmCommit && validation.validationId}
              <div class="commit-confirmation">
                <strong>Import from {sourceName}</strong>
                <span>Daena saves these changes in a single transaction. Your source files stay untouched.</span>
                {#if validation.mapCount}<span
                    >Mapped items add source information, attachments and selected relationships. Their text and fields
                    will not replace existing content.</span
                  >{/if}
                {#if validation.warningCount}
                  <label
                    ><input type="checkbox" disabled={committing} bind:checked={acknowledgeWarnings} />
                    I reviewed and accept the {importCount(validation.warningCount, "warning")}.</label>
                {/if}
                <button
                  type="button"
                  disabled={committing}
                  onclick={() => {
                    confirmCommit = false;
                    acknowledgeWarnings = false;
                  }}>Back to mapping</button>
              </div>
            {/if}
          </section>
        {/if}
        <div class="preview-grid" hidden={confirmCommit} inert={committing || confirmCommit}>
          <ImportReviewList
            bind:this={reviewList}
            {rows}
            selected={selectedOffset}
            types={catalog.entityTypes}
            onSelect={inspect}
            onApply={applyBulk}
            loading={planLoading} />
          <section
            class="item-inspector"
            bind:this={inspector}
            tabindex="-1"
            aria-label="Selected staged item"
            aria-busy={previewLoading}>
            {#if previewLoading || (!index && planLoading)}
              <div class="empty-inspector" role="status">
                <LoaderCircle class="spinner" size={20} />{index ? "Loading item…" : "Preparing preview…"}
              </div>
            {:else if !index || (!inspectedItem && error)}
              <div class="empty-inspector">
                <button
                  type="button"
                  class="secondary-button"
                  onclick={() => (index ? inspect(selectedOffset) : preparePreview())}>Retry preview</button>
              </div>
            {:else if inspectedItem?.kind === "object"}
              {@const object = selectedObject()!}
              {@const matches = index.duplicates[object.id] ?? []}
              {@const selectedTarget = existingTargetId(object)}
              <div class="inspector-heading">
                <div>
                  <span class="kicker">DOCUMENT</span>
                  <h3>{object.title}</h3>
                  <small>{object.source_path}</small>
                </div>
                <span class="format-badge">{stagedDocumentFormat(object)}</span>
              </div>
              {#if matches.length}
                <div class="match">
                  <strong
                    >{decisions[object.id] ? "Previously imported" : "Choose how to handle this duplicate"}</strong>
                  {#each matches as id}
                    <div>
                      <span>{entityName(id)}</span>
                      <button
                        type="button"
                        disabled={!entityById.has(id) || selectedTarget === id}
                        onclick={() => setExistingTarget(object, id)}
                        >{selectedTarget === id ? "Selected" : "Map to this entity"}</button>
                    </div>
                  {/each}
                </div>
              {/if}
              <div class="decision-card">
                <label>
                  <span>Import action</span>
                  <select
                    value={decisions[object.id]?.kind ?? ""}
                    onchange={(event) => {
                      setObjectAction(object, event.currentTarget.value as ImportObjectDecision["kind"] | "");
                    }}>
                    <option value="">{matches.length ? "Choose an action" : "Create (default)"}</option>
                    <option value="create">Create new entity</option>
                    <option value="skip">Skip this item</option>
                    <option value="map_to_existing" disabled={!liveEntities.length}>Map to existing entity</option>
                  </select>
                </label>
                {#if objectDecision(object).kind === "map_to_existing"}
                  <label>
                    <span>Find an existing entity</span>
                    <input type="search" placeholder="Name, type or ID" bind:value={targetSearch} />
                  </label>
                  <label class="full">
                    <span>Existing entity</span>
                    <select
                      value={selectedTarget}
                      onchange={(event) => setExistingTarget(object, event.currentTarget.value)}>
                      <option value="" disabled>Choose an entity</option>
                      {#if selectedTarget && !targetMatches.slice(0, 100).some((e) => e.id === selectedTarget)}
                        <option value={selectedTarget}>{entityName(selectedTarget)}</option>
                      {/if}
                      {#each targetMatches.slice(0, 100) as entity}
                        <option value={entity.id}>{entityName(entity.id)} · {entity.id.slice(0, 8)}</option>
                      {/each}
                    </select>
                    {#if targetMatches.length > 100}<small
                        >Showing 100 of {targetMatches.length}. Narrow the search to find more.</small>
                    {:else if !targetMatches.length}<small>No matching entities</small>{/if}
                  </label>
                  <p class="full">
                    Keeps the existing name, body and fields. Adds source information, attachments and any mapped
                    relationships. The source text will not be imported.
                  </p>
                {:else if objectDecision(object).kind === "skip"}
                  <p>This document and its attachments will be skipped. Links to it won’t create relationships.</p>
                {:else if matches.length && !decisions[object.id]}
                  <p>Choose whether to create a new copy, skip this document or use an existing entity.</p>
                {:else}
                  <p>Creates a separate entity with this document and its mapped fields.</p>
                {/if}
              </div>
              {@const creating = objectDecision(object).kind === "create"}
              {@const linkKinds = relationshipSources(object)}
              {#if creating || (selectedTarget && linkKinds.length)}
                <div class="mapping-card">
                  <div class="mapping-heading">
                    <div>
                      <span class="kicker">MAPPING</span><strong
                        >{!creating
                          ? "Relationships for " + entityName(selectedTarget)
                          : planLoading
                            ? "Updating candidate plan…"
                            : typeNames.get(effectiveEntityType(object)) ||
                              effectiveEntityType(object) ||
                              "Needs a type"}</strong>
                    </div>
                    {#if creating && !planLoading && effectiveEntityType(object)}<CircleCheck
                        size={17}
                        strokeWidth={1.8} />{/if}
                  </div>
                  <div class="scope-tabs" role="group" aria-label="Mapping override scope">
                    <button
                      class:active={mappingScope === "global"}
                      type="button"
                      onclick={() => (mappingScope = "global")}>All items</button>
                    <button
                      class:active={mappingScope === "category"}
                      type="button"
                      disabled={selectedCategories().length === 0}
                      onclick={() => {
                        mappingCategory = mappingCategory || selectedCategories()[0] || "";
                        mappingScope = "category";
                      }}>Category</button>
                    <button
                      class:active={mappingScope === "folder"}
                      type="button"
                      disabled={!selectedFolder()}
                      onclick={() => (mappingScope = "folder")}>Folder</button>
                    <button class:active={mappingScope === "item"} type="button" onclick={() => (mappingScope = "item")}
                      >This item</button>
                  </div>
                  <small
                    >{mappingScope === "global"
                      ? "Applies to every document, including those outside the current filter. More specific choices take priority."
                      : mappingScope === "item"
                        ? "Only this document. Item choices override folder, category and global mappings."
                        : mappingScope === "folder"
                          ? "Applies to this folder and its subfolders, unless an item has its own mapping."
                          : "Category mappings override global choices. Folder and item mappings take priority."}</small>
                  {#if mappingScope === "category" && selectedCategories().length > 0}
                    <label>
                      <span>Source category</span>
                      <select bind:value={mappingCategory}>
                        {#each selectedCategories() as category}<option value={category}>{category}</option>{/each}
                      </select>
                    </label>
                  {/if}
                  {#if creating}
                    <label
                      ><span>Entity type</span><select
                        value={currentDecision().entityType ?? ""}
                        onchange={(event) => setEntityType(event.currentTarget.value)}>
                        <option value=""
                          >{mappingScope === "global" ? "Choose a type" : "Inherit broader mapping"}</option>
                        {#each catalog.entityTypes as choice}<option value={choice.id}
                            >{choice.moduleName} · {choice.label}</option
                          >{/each}
                      </select></label>
                    {#each object.mapping_hints ?? [] as hint}
                      {#if hint.kind === "entity_type" && typeof hint.suggested_value === "string"}
                        <small>Source suggests {hint.suggested_value}{hint.reason ? " · " + hint.reason : ""}</small>
                      {/if}
                    {/each}
                    {#if Object.keys(object.fields ?? {}).length > 0}
                      <div class="mapping-fields">
                        <span>Source fields</span>{#each Object.keys(object.fields ?? {}).sort() as sourceKey}<label
                            ><span class="source-field"
                              ><code>{sourceKey}</code><small>{previewValue(object.fields?.[sourceKey])}</small></span
                            ><select
                              value={currentDecision().fieldMappings?.[sourceKey] ?? ""}
                              onchange={(event) => setFieldMapping(sourceKey, event.currentTarget.value)}
                              ><option value=""
                                >{mappingScope === "global"
                                  ? "Preserve as unmapped metadata"
                                  : "Inherit broader mapping"}</option
                              >{#each fieldsForEntity(effectiveEntityType(object)) as choice}<option value={choice.id}
                                  >{choice.moduleName} · {choice.label}</option
                                >{/each}</select
                            ></label
                          >{/each}
                      </div>
                    {/if}
                  {/if}
                  {#if linkKinds.length}
                    <div class="mapping-fields">
                      <span>Resolved source links</span>
                      <small
                        >Choices match the known types of this document and its linked targets. Skipped targets are
                        excluded.</small>
                      {#each linkKinds as sourceKey}
                        {@const choices = relationshipsFor(object, sourceKey)}
                        {@const selected = currentDecision().relationshipMappings?.[sourceKey] ?? ""}
                        {@const incompatible = selected && !choices.some((choice) => choice.id === selected)}
                        <label>
                          <code>{sourceKey}</code>
                          <select
                            value={selected}
                            disabled={planLoading || (!choices.length && !selected)}
                            onchange={(event) => setFieldMapping(sourceKey, event.currentTarget.value, true)}>
                            <option value=""
                              >{mappingScope === "global"
                                ? "Do not create relationships"
                                : "Inherit broader mapping"}</option>
                            {#if incompatible}<option value={selected} disabled>{selected} · Check mapping</option>{/if}
                            {#each choices as choice}<option value={choice.id}
                                >{choice.moduleName} · {choice.label}</option
                              >{/each}
                          </select>
                        </label>
                        {#if !planLoading && incompatible}
                          <small>Check the selected relationship against this document’s current targets.</small>
                        {:else if !planLoading && !choices.length}
                          <small>No compatible relationship is available for these links.</small>
                        {/if}
                      {/each}
                    </div>
                  {/if}
                  {#if mappingScope === "folder" && selectedFolder()}<small
                      >Overrides items under <code>{selectedFolder()}</code>.</small
                    >{/if}
                  {#if mappingScope === "category" && mappingCategory}<small
                      >Overrides items tagged with source category <code>{mappingCategory}</code>.</small
                    >{/if}
                </div>
              {/if}
              {#if (object.aliases?.length ?? 0) > 0 || (object.tags?.length ?? 0) > 0 || Object.keys(object.metadata ?? {}).length > 0}
                <div class="source-context">
                  <span class="kicker">SOURCE CONTEXT</span>
                  {#if object.aliases?.length}<p><strong>Aliases</strong>{object.aliases.join(", ")}</p>{/if}
                  {#if object.tags?.length}<p><strong>Tags / categories</strong>{object.tags.join(", ")}</p>{/if}
                  {#each Object.entries(object.metadata ?? {}).sort( ([left], [right]) => left.localeCompare(right) ) as [key, value]}
                    <p><strong>{key}</strong>{previewValue(value)}</p>
                  {/each}
                </div>
              {/if}
              <div class="document-preview">
                <span class="kicker">SOURCE PREVIEW</span>
                <pre>{object.body?.body ?? "No document body."}</pre>
              </div>
              {#if (object.links ?? []).length}
                <div class="diagnostics">
                  <span class="kicker">DISCOVERED LINKS</span>
                  {#each object.links ?? [] as link}
                    <p class={link.resolution === "missing" ? "error" : ""}>
                      <strong>{link.kind}</strong>{link.target} · {link.resolution}
                      {#if link.resolved_object_id}
                        {@const linked = lookup.objects.get(link.resolved_object_id)}
                        {#if linked}<button
                            type="button"
                            onclick={() => {
                              reviewList?.reveal(linked.offset);
                              void inspect(linked.offset, true);
                            }}>{linked.path}</button
                          >{/if}
                      {/if}
                      {#each link.candidate_object_ids ?? [] as id}
                        {@const candidate = lookup.objects.get(id)}
                        {#if candidate}<small>{candidate.path}</small>{/if}
                      {/each}
                    </p>
                  {/each}
                </div>
              {/if}
              {#if object.diagnostics?.length}<div class="diagnostics">
                  <span class="kicker">DIAGNOSTICS</span>{#each object.diagnostics as diagnostic}<p
                      class={diagnostic.severity}>
                      <strong>{diagnostic.code}</strong>{diagnostic.message}
                    </p>{/each}
                </div>{/if}
              {#if Object.keys(object.raw_source_data ?? {}).length > 0}<details>
                  <summary>Raw source data</summary>
                  <pre>{JSON.stringify(object.raw_source_data, null, 2)}</pre>
                </details>{/if}
            {:else if inspectedItem?.kind === "unsupported"}
              <div class="unsupported-detail">
                <AlertTriangle size={24} strokeWidth={1.7} /><span class="kicker">UNSUPPORTED SOURCE DATA</span>
                <h3>{inspectedItem.value.source_path}</h3>
                <p>{inspectedItem.value.reason}</p>
                <pre>{JSON.stringify(inspectedItem.value.raw_metadata ?? {}, null, 2)}</pre>
              </div>
            {:else if inspectedItem?.kind === "diagnostic"}
              <div class="unsupported-detail">
                <AlertTriangle size={24} strokeWidth={1.7} /><span class="kicker">{inspectedItem.value.severity}</span>
                <h3>{inspectedItem.value.source_path ?? inspectedItem.value.code}</h3>
                <p>{inspectedItem.value.message}</p>
              </div>
            {:else if inspectedItem?.kind === "asset"}
              <div class="unsupported-detail">
                <FileText size={24} strokeWidth={1.7} /><span class="kicker">ASSET</span>
                <h3>{inspectedItem.value.filename}</h3>
                <p>
                  {inspectedItem.value.source_path} · {inspectedItem.value.size.toLocaleString()} bytes ·
                  {inspectedItem.value.mime_type ?? "unknown media type"}
                </p>
                {#if inspectedItem.value.owner_object_id}
                  {@const owner = lookup.objects.get(inspectedItem.value.owner_object_id)}
                  {#if owner}<button
                      type="button"
                      class="secondary-button"
                      onclick={() => {
                        reviewList?.reveal(owner.offset);
                        void inspect(owner.offset, true);
                      }}>View owner · {owner.path}</button
                    >{/if}
                {:else}<p>Unreferenced attachment. This file will be skipped.</p>{/if}
                {#each inspectedItem.value.diagnostics ?? [] as diagnostic}<p>{diagnostic.message}</p>{/each}
                <pre>{JSON.stringify(
                    {
                      contentHash: inspectedItem.value.content_hash,
                      ownerObjectId: inspectedItem.value.owner_object_id,
                      relationship: inspectedItem.value.relationship,
                    },
                    null,
                    2,
                  )}</pre>
              </div>
            {:else}<div class="empty-inspector">Select an item to inspect it.</div>{/if}
          </section>
        </div>
      </div>
    {/if}

    <footer class="import-footer">
      <div>
        <strong
          >{report
            ? "Import committed"
            : committing
              ? "Saving changes…"
              : counts.pending
                ? importCount(counts.pending, "missing target selection")
                : "No project changes yet"}</strong>
        <span
          >{report
            ? `Request ${report.requestId.slice(0, 12)}`
            : index
              ? `${counts.create} create · ${counts.map_to_existing} map · ${counts.skip} skip` +
                (counts.duplicates ? " · " + counts.duplicates + " undecided" : "")
              : "Preview before importing"}</span>
      </div>
      <div>
        {#if status?.state === "ready" && !report}
          <button class="secondary-button" type="button" disabled={validating || committing || busy} onclick={startOver}
            >Start over</button>
          <button
            class={validation?.validationId ? "secondary-button" : "primary-button"}
            type="button"
            disabled={validating || committing || busy || !index || counts.pending > 0 || !plan?.objects.length}
            onclick={validatePlan}>{validating ? "Validating…" : "Validate plan"}</button>
          {#if validation?.validationId && validation.errorCount === 0 && !confirmCommit}
            <button class="primary-button" type="button" onclick={() => (confirmCommit = true)}>Review commit</button>
          {:else if validation?.validationId && validation.errorCount === 0 && confirmCommit}
            <button
              class="primary-button"
              type="button"
              disabled={committing || (validation.warningCount > 0 && !acknowledgeWarnings)}
              onclick={commitPlan}>{committing ? "Committing…" : "Commit import"}</button>
          {/if}
        {/if}
        {#if report}<button class="secondary-button" type="button" disabled={committing} onclick={startOver}
            >Import another source</button
          >{/if}
        <button
          class={report ? "primary-button" : "secondary-button"}
          type="button"
          disabled={committing || busy}
          onclick={() => void closeDialog()}>Close</button>
      </div>
    </footer>
  </div>
</div>

<style>
.import-backdrop {
  position: fixed;
  z-index: 95;
  inset: 0;
  padding: 18px;
  background: rgba(37, 37, 31, 0.42);
  display: grid;
  place-items: center;
}
.import-dialog {
  width: min(1180px, 100%);
  height: min(820px, calc(100vh - 36px));
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 15px;
  background: var(--surface);
  box-shadow: 0 28px 80px rgba(30, 34, 27, 0.3);
  outline: none;
}
.import-header,
.import-footer {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 18px;
  padding: 18px 22px;
  border-bottom: 1px solid var(--line);
}
.source-stats {
  margin: auto 0 auto auto;
  color: var(--ink-soft);
  flex-shrink: 0;
  font-size: 12px;
}
.import-header h2 {
  margin: 3px 0 0;
  font: 700 22px/1.2 var(--font-display, Georgia, serif);
  color: var(--ink);
}
.import-header p {
  margin: 5px 0 0;
  color: var(--ink-soft);
  font-size: 12px;
}
.kicker {
  display: block;
  color: var(--accent);
  font-size: 9px;
  font-weight: 750;
  letter-spacing: 0.09em;
  text-transform: uppercase;
}
.icon-button {
  width: 31px;
  height: 31px;
  display: grid;
  place-items: center;
  flex: none;
  border: 0;
  border-radius: 8px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  cursor: pointer;
}
.source-step,
.analysis-step,
.empty-step {
  width: min(620px, calc(100% - 40px));
  margin: auto;
  display: grid;
  gap: 20px;
  padding: 30px;
}
.source-step label,
.mapping-card label,
.decision-card label,
.commit-confirmation label {
  display: grid;
  gap: 6px;
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 650;
}
.source-step select,
.mapping-card select,
.decision-card select {
  --control-min-height: 39px;
  min-height: var(--control-min-height);
  width: 100%;
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
  color: var(--ink);
}
.source-step small,
.mapping-card small {
  color: var(--ink-faint);
  font-size: 11px;
}
.source-step fieldset {
  padding: 0;
  border: 0;
}
.source-step legend {
  margin-bottom: 8px;
  color: var(--ink-soft);
  font-size: 11px;
  font-weight: 650;
}
.source-kinds {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
}
.source-kinds label {
  grid-template-columns: 20px 24px 1fr;
  align-items: center;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
  cursor: pointer;
}
.source-kinds label.active {
  border-color: var(--theme-warning-border, #9e7550);
  box-shadow: 0 0 0 2px rgba(180, 119, 63, 0.1);
}
.source-kinds label span {
  display: grid;
  gap: 2px;
}
.source-kinds input {
  accent-color: var(--accent-dark);
}
.primary-button,
.secondary-button,
.scope-tabs button {
  min-height: 36px;
  padding: 8px 13px;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
}
.primary-button {
  border: 1px solid var(--accent-dark);
  background: var(--accent-dark);
  color: #fff;
}
.secondary-button,
.scope-tabs button {
  border: 1px solid var(--line);
  background: transparent;
  color: var(--ink-soft);
}
button:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}
.analysis-step,
.empty-step {
  place-items: center;
  text-align: center;
}
.analysis-step h3,
.empty-step h3 {
  margin: 4px 0;
  color: var(--ink);
}
.analysis-step p,
.empty-step p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
}
.spinner {
  animation: spin 1s linear infinite;
}
.progress-grid,
.summary-row {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 8px;
  width: 100%;
}
.progress-grid {
  grid-template-columns: repeat(4, 1fr);
}
.progress-grid div,
.summary-row div {
  display: grid;
  gap: 3px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
}
.progress-grid strong,
.summary-row strong {
  font: 700 18px/1 var(--font-display, Georgia, serif);
}
.progress-grid span,
.summary-row span {
  color: var(--ink-soft);
  font-size: 9px;
  text-transform: uppercase;
  letter-spacing: 0.04em;
}
.current-path {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.message {
  margin: 10px 22px 0;
  padding: 9px 11px;
  border-radius: 8px;
  font-size: 11px;
  line-height: 1.4;
}
.error-message {
  background: var(--theme-danger-bg, #fbeae5);
  color: var(--theme-danger-text, #913f2b);
}
.warning-message {
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--theme-warning-bg, #fff2d8);
  color: var(--theme-warning-text, #79571e);
}
.validation-panel {
  display: grid;
  gap: 8px;
  margin-bottom: 10px;
  padding: 10px 12px;
  border: 1px solid var(--theme-success-border, #a8c4b3);
  border-radius: 9px;
  background: var(--theme-success-bg, #eef6f1);
  color: var(--accent-dark);
  flex: none;
  font-size: 12px;
}
.validation-panel.invalid {
  border-color: var(--theme-danger-border, #dfb3a6);
  background: var(--theme-danger-bg, #fbeae5);
  color: var(--theme-danger-text, #913f2b);
}
.validation-panel > div:first-child,
.commit-confirmation {
  display: grid;
  gap: 3px;
}
.validation-panel ul {
  max-height: 95px;
  list-style: none;
  margin: 0;
  padding: 0;
  overflow: auto;
}
.validation-panel li.warning {
  color: var(--theme-warning-text, #79571e);
}
.commit-confirmation {
  padding-top: 8px;
  border-top: 1px solid currentColor;
}
.commit-confirmation label {
  display: flex;
  align-items: center;
  font-weight: 600;
}
.preview-shell {
  min-height: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  padding: 12px 16px 0;
}
.summary-row {
  margin-bottom: 10px;
}
.summary-row div {
  padding: 9px 11px;
}
.summary-row .needs-attention {
  border-color: var(--theme-warning-border, #d4a14f);
  background: var(--theme-warning-bg, #fff8e9);
}
.preview-grid {
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(300px, 32%) minmax(0, 1fr);
  flex: 1;
  border: 1px solid var(--line);
  border-radius: 11px 11px 0 0;
  overflow: hidden;
}
.inspector-heading,
.mapping-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.preview-grid[hidden] {
  display: none;
}
.import-dialog:not(.wide) {
  width: min(700px, 100%);
  height: auto;
  max-height: calc(100vh - 36px);
}
.import-header > div {
  min-width: 0;
}
.import-header .kicker {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.source-step,
.analysis-step,
.empty-step {
  overflow: auto;
}
.source-kinds label:has(input:disabled) {
  opacity: 0.52;
  cursor: default;
}
.import-header,
.import-footer {
  flex: none;
}
.preview-shell > .message {
  margin: 0 0 8px;
}
.message {
  overflow: auto;
  max-height: 95px;
  flex: none;
}
.validation-panel li {
  padding: 3px 0;
  overflow-wrap: anywhere;
}
.validation-panel button,
.match button,
.diagnostics button {
  border: 0;
  padding: 0;
  background: transparent;
  color: inherit;
  text-decoration: underline;
  cursor: pointer;
  font: inherit;
  font-weight: 650;
  text-align: left;
}
.validation-panel li button {
  margin-right: 7px;
}
.issue-pages {
  display: flex;
  gap: 12px;
  align-items: center;
}
.confirming {
  overflow: auto;
}
.confirming .validation-panel {
  padding: 24px;
  margin: auto;
  width: min(720px, 100%);
  gap: 16px;
  font-size: 14px;
  line-height: 1.6;
}
.confirming .validation-panel ul {
  max-height: 24vh;
}
.commit-confirmation {
  gap: 8px;
}
.commit-confirmation label {
  font-size: 13px;
}
.match {
  margin-top: 12px;
  padding: 12px;
  background: var(--theme-warning-bg, #fff2d8);
  color: var(--theme-warning-text, #79571e);
  border-radius: 8px;
  display: grid;
  gap: 7px;
  font-size: 12px;
}
.match > div {
  display: flex;
  gap: 12px;
  justify-content: space-between;
}
.decision-card .full {
  grid-column: 1/-1;
}
.decision-card p {
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.5;
  margin: auto 0;
}
.decision-card input {
  min-height: 39px;
  min-width: 0;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
  color: var(--ink);
  padding: 7px 10px;
}
.item-inspector:focus {
  outline-offset: -3px;
}
.mapping-card label,
.decision-card label,
.mapping-card select,
.decision-card select {
  min-width: 0;
}
.item-inspector {
  overflow-wrap: anywhere;
  min-width: 0;
  overflow: auto;
  padding: 16px 18px;
}
.inspector-heading h3 {
  margin: 3px 0;
  font: 700 19px/1.2 var(--font-display, Georgia, serif);
}
.inspector-heading small {
  color: var(--ink-faint);
  font-size: 10px;
}
.format-badge {
  padding: 5px 8px;
  border-radius: 6px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  font-size: 10px;
}
.mapping-card {
  display: grid;
  gap: 12px;
  margin-top: 14px;
  padding: 13px;
  border: 1px solid var(--theme-warning-border, #ded8ca);
  border-radius: 10px;
  background: var(--theme-warning-bg, #faf8f2);
}
.decision-card {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  margin-top: 14px;
  padding: 12px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
}
.mapping-heading strong {
  font-size: 12px;
}
.scope-tabs {
  display: flex;
  gap: 5px;
}
.scope-tabs button {
  min-height: 29px;
  padding: 5px 9px;
}
.scope-tabs button.active {
  border-color: var(--accent-dark);
  background: var(--accent-dark);
  color: #fff;
}
.mapping-fields {
  display: grid;
  gap: 7px;
}
.mapping-fields > span {
  color: var(--ink-soft);
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
}
.mapping-fields label {
  grid-template-columns: minmax(90px, 1fr) 2fr;
  align-items: center;
}
.mapping-fields code,
.mapping-card small code {
  font-size: 10px;
}
.source-field {
  min-width: 0;
  display: grid;
  gap: 2px;
}
.source-field small {
  overflow: hidden;
  color: var(--ink-faint);
  font-size: 9px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.document-preview,
.diagnostics,
.source-context {
  display: grid;
  gap: 7px;
  margin-top: 14px;
}
.source-context {
  padding: 11px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
}
.source-context p {
  display: grid;
  grid-template-columns: minmax(110px, 0.7fr) 2fr;
  gap: 8px;
  margin: 0;
  color: var(--ink-soft);
  font-size: 10px;
}
.source-context strong {
  color: var(--ink);
}
.document-preview pre,
.unsupported-detail pre,
details pre {
  max-height: 280px;
  margin: 0;
  padding: 13px;
  overflow: auto;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
  color: var(--ink);
  font:
    12px/1.55 ui-monospace,
    SFMono-Regular,
    Menlo,
    monospace;
  white-space: pre-wrap;
}
.diagnostics p {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 8px;
  margin: 0;
  padding: 8px;
  border-radius: 7px;
  background: var(--theme-warning-bg, #fff4e4);
  color: var(--theme-warning-text, #775421);
  font-size: 11px;
}
.diagnostics p small {
  grid-column: 2;
  color: inherit;
  opacity: 0.75;
}
.diagnostics p.error,
.diagnostics p.fatal {
  background: var(--theme-danger-bg, #fbeae5);
  color: var(--theme-danger-text, #913f2b);
}
.unsupported-detail,
.empty-inspector {
  min-height: 280px;
  display: grid;
  place-items: start;
  align-content: center;
  justify-items: center;
  text-align: center;
  color: var(--ink-soft);
}
.unsupported-detail h3 {
  margin: 4px 0;
  color: var(--ink);
}
.unsupported-detail p {
  margin: 3px 0 12px;
  font-size: 12px;
}
.unsupported-detail pre {
  width: 100%;
  text-align: left;
}
.import-footer {
  align-items: center;
  border-top: 1px solid var(--line);
  border-bottom: 0;
  padding: 11px 18px;
}
.import-footer > div {
  display: flex;
  align-items: center;
  gap: 8px;
}
.import-footer > div:first-child {
  display: grid;
  gap: 2px;
}
.import-footer strong {
  font-size: 11px;
  color: var(--ink);
}
.import-footer span {
  font-size: 10px;
  color: var(--ink-faint);
}
details {
  margin-top: 12px;
}
details summary {
  cursor: pointer;
  color: var(--ink-soft);
  font-size: 11px;
}
@keyframes spin {
  to {
    transform: rotate(360deg);
  }
}
@media (max-width: 760px) {
  .import-backdrop {
    padding: 8px;
  }
  .import-dialog {
    height: calc(100vh - 16px);
  }
  .preview-grid {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(165px, 40%) 1fr;
  }
  .import-footer,
  .import-footer > div {
    flex-wrap: wrap;
  }
  .import-footer > div:first-child {
    display: none;
  }
  .summary-row {
    grid-template-columns: repeat(3, 1fr);
  }
  .source-kinds {
    grid-template-columns: 1fr;
  }
  .import-header p {
    display: none;
  }
}
</style>
