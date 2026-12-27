<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { onMount, type Snippet } from "svelte";
import {
  AlertTriangle,
  Archive,
  Boxes,
  BookOpen,
  Check,
  ChevronRight,
  Layers,
  CircleCheck,
  DatabaseBackup,
  DatabaseZap,
  Download,
  FileCog,
  FolderOpen,
  GitBranch,
  Import as ImportIcon,
  Puzzle,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
  Wrench,
  X,
} from "@lucide/svelte";
import SettingsLayout from "$lib/shell/SettingsLayout.svelte";
import { project } from "$lib/project/client";
import type { ProjectSection } from "$lib/modules/workspace";
import { confirmDialog } from "$lib/dialogs.svelte";
import { setSchemaEditorDiscardPrompt } from "$lib/schemaEditorGuard";
import ExtensionBackups from "$lib/plugins/ExtensionBackups.svelte";
import type { GitStatus, PluginAdminEntry } from "$lib/project/types";
import ArchivedDocumentsPanel from "$lib/ArchivedDocumentsPanel.svelte";

type ProjectSummary = {
  name: string;
  root: string;
  indexStatus: string;
  sync: { state: string; dirty_count: number; export_error: string | null };
  aiEnabled: boolean;
};

let {
  section = $bindable("overview" as ProjectSection),
  summary,
  diagnostics = [],
  gitStatus = null,
  archivedCount = 0,
  extensions,
  fields,
  ai,
  snapshots,
  onClose,
  onBeforeNavigate,
  onImportExternal,
  onExportMarkdown,
  onPortableBackup,
  onRecoveryBackup,
  onRestoreRecoveryBackup,
  onRestoreRecoveryCopy,
  onOpenRecoveredProject,
  adminPlugins,
  onImportCheckpoint,
  onRebuildIndex,
  onSeedExample,
  typeLabel,
  onArchiveChanged,
  onArchiveToast,
  themePacks = [],
  projectThemePack = { mode: "follow" },
  projectThemeError = null,
  onProjectThemePackChange,
}: {
  section?: ProjectSection;
  summary: ProjectSummary;
  diagnostics?: string[];
  gitStatus?: GitStatus | null;
  archivedCount?: number;
  extensions: Snippet;
  fields: Snippet;
  ai: Snippet;
  snapshots: Snippet;
  onClose: () => void;
  onBeforeNavigate?: (next: ProjectSection | null) => boolean | Promise<boolean>;
  onImportExternal: () => void;
  onExportMarkdown: () => Promise<void>;
  onPortableBackup: () => Promise<string>;
  onRecoveryBackup: () => Promise<string>;
  onRestoreRecoveryBackup: (path: string) => Promise<boolean>;
  onRestoreRecoveryCopy: (path: string) => Promise<string>;
  onOpenRecoveredProject: (path: string) => Promise<void>;
  adminPlugins: PluginAdminEntry[] | null;
  onImportCheckpoint: () => Promise<void>;
  onRebuildIndex: () => Promise<void>;
  onSeedExample: () => Promise<void>;
  typeLabel: (entityType: string | null) => string;
  onArchiveChanged?: () => void;
  onArchiveToast?: (message: string) => void;
  themePacks?: Array<{ pluginId: string; themeId: string; name: string }>;
  projectThemePack?: { mode: "follow" } | { mode: "builtin" } | { mode: "pack"; pluginId: string; themeId: string };
  projectThemeError?: string | null;
  onProjectThemePackChange?: (
    next: { mode: "follow" } | { mode: "builtin" } | { mode: "pack"; pluginId: string; themeId: string },
  ) => void;
} = $props();

let actionBusy = $state(false);
let actionMessage = $state("");
let actionError = $state("");
let recoveryPath = $state("");

function projectThemeValue() {
  if (projectThemePack.mode === "pack") return `${projectThemePack.pluginId}/${projectThemePack.themeId}`;
  return projectThemePack.mode;
}
function projectThemeFromValue(value: string) {
  if (value === "builtin") return { mode: "builtin" as const };
  if (value === "follow") return { mode: "follow" as const };
  const slash = value.indexOf("/");
  return {
    mode: "pack" as const,
    pluginId: value.slice(0, slash),
    themeId: value.slice(slash + 1),
  };
}

onMount(() => {
  setSchemaEditorDiscardPrompt(() =>
    confirmDialog({
      title: $ui("Discard unsaved Fields & Types changes?"),
      message: $ui("Your edits to types, fields, and templates will be lost."),
      confirmLabel: $ui("Discard"),
      danger: true,
    }),
  );
  return () => setSchemaEditorDiscardPrompt(null);
});

const checkpointCurrent = $derived(summary.sync.state === "clean" && !summary.sync.dirty_count &&
  !summary.sync.export_error && !diagnostics.length);
const checkpointDetail = $derived.by(() => {
  const { export_error, dirty_count } = summary.sync;
  if (export_error) return $nativeErrorText(export_error);
  if (diagnostics.length) return diagnostics[0];
  if (dirty_count > 0)
    return $ui(dirty_count === 1 ? "{0} portable change pending" : "{0} portable changes pending", dirty_count);
  return checkpointCurrent ? $ui("Portable project files are up to date.") : $ui("Review portable files");
});
const snapshotConflictCount = $derived(gitStatus?.unmerged_paths.length ?? 0);
const snapshotChangeCount = $derived(gitStatus?.canonical_changes.length ?? 0);
const snapshotDetail = $derived.by(() => {
  if (!gitStatus) return $ui("Could not check history. Open Snapshots to try again.");
  if (!gitStatus.repository) return $ui("History is not set up for this project.");
  const branch = gitStatus.branch || $ui("Detached history");
  const history = gitStatus.head ? $ui("Latest snapshot · {0}.", gitStatus.head.slice(0, 10)) : $ui("No local snapshots yet.");
  if (snapshotConflictCount)
    return branch + " · " + $ui(snapshotConflictCount === 1 ? "{0} snapshot conflict" : "{0} snapshot conflicts", snapshotConflictCount);
  const changes = snapshotChangeCount
    ? $ui(snapshotChangeCount === 1 ? "{0} snapshot-ready change" : "{0} snapshot-ready changes", snapshotChangeCount)
    : "";
  return [branch, history, changes].filter(Boolean).join(" · ");
});
const missingPack = $derived(projectThemePack.mode === "pack" &&
  !themePacks.some(pack => pack.pluginId + "/" + pack.themeId === projectThemeValue()));

async function goToSection(next: ProjectSection) {
  if (next === section) return;
  if (onBeforeNavigate && !(await onBeforeNavigate(next))) return;
  section = next;
}

async function handleClose() {
  if (onBeforeNavigate && !(await onBeforeNavigate(null))) return;
  onClose();
}

async function runAction(action: () => Promise<void>, success: string) {
  if (actionBusy) return;
  actionBusy = true;
  actionMessage = "";
  actionError = "";
  try {
    await action();
    if (success) actionMessage = success;
  } catch (cause) {
    actionError = cause instanceof Error ? cause.message : String(cause);
  } finally {
    actionBusy = false;
  }
}

async function createPortableBackup() {
  await runAction(async () => {
    const path = await onPortableBackup();
    actionMessage = $ui("Portable backup created at {0}", path);
  }, "");
}

async function createRecoveryBackup() {
  await runAction(async () => {
    recoveryPath = await onRecoveryBackup();
    actionMessage = $ui("Recovery backup created at {0}", recoveryPath);
  }, "");
}

async function pickRestorePath() {
  try {
    const selection = await project.pickDirectory();
    const path = typeof selection === "string" ? selection : Array.isArray(selection) ? selection[0] : null;
    if (path) recoveryPath = path;
  } catch {
    // Picker cancellation is not a project failure.
  }
}

async function restoreRecoveryCopy() {
  const source = recoveryPath.trim();
  if (!source) return;
  await runAction(async () => {
    const path = await onRestoreRecoveryCopy(source);
    actionMessage = `Open the recovered project at ${path}. Your current project is unchanged.`;
  }, "");
}

async function restoreRecoveryBackup() {
  const source = recoveryPath.trim();
  if (!source) return;
  const confirmed = await confirmDialog({
    title: $ui("Restore recovery backup?"),
    message: $ui("Daena will archive your current project in .daena/backups, then replace the runtime and portable files with the selected recovery copy."),
    confirmLabel: $ui("Restore"),
    danger: true,
  });
  if (!confirmed) return;
  await runAction(async () => {
    if (await onRestoreRecoveryBackup(source)) actionMessage = $ui("Recovery backup restored.");
  }, "");
}

async function seedExampleProject() {
  const confirmed = await confirmDialog({
    title: $ui("Add example world?"),
    message: $ui("This replaces the current project’s entries, links, documents and assets. Use only in a disposable test project."),
    confirmLabel: $ui("Replace project content"),
    danger: true,
  });
  if (confirmed) await runAction(onSeedExample, $ui("Example world added."));
}
</script>

<SettingsLayout
  kind="project"
  title={summary.name}
  scope={$ui("Project settings")}
  sections={$ui("Project sections")}
  onBack={handleClose}>
  {#snippet navigation()}
    <button
      aria-current={section === "overview" ? "page" : undefined}
      onclick={() => void goToSection("overview")}>
      <Boxes size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Overview")}
    </button>
    <button
      aria-current={section === "data" ? "page" : undefined}
      onclick={() => void goToSection("data")}>
      <DatabaseBackup size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Data & recovery")}
    </button>
    <button
      aria-current={section === "extensions" ? "page" : undefined}
      onclick={() => void goToSection("extensions")}>
      <Puzzle size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Extensions")}
    </button>
    <button
      aria-current={section === "fields" ? "page" : undefined}
      onclick={() => void goToSection("fields")}>
      <SlidersHorizontal size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Fields & Types")}
    </button>
    <button
      aria-current={section === "ai" ? "page" : undefined}
      onclick={() => void goToSection("ai")}>
      <Layers size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("AI")}
    </button>
    <button
      aria-current={section === "snapshots" ? "page" : undefined}
      onclick={() => void goToSection("snapshots")}>
      <GitBranch size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Snapshots")}
      {#if snapshotConflictCount || snapshotChangeCount}<span class="nav-count">{snapshotConflictCount || snapshotChangeCount}</span>{/if}
    </button>
    <button
      aria-current={section === "archive" ? "page" : undefined}
      onclick={() => void goToSection("archive")}>
      <Archive size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Archive")}
      {#if archivedCount > 0}<span class="nav-count">{archivedCount}</span>{/if}
    </button>
    <button
      aria-current={section === "advanced" ? "page" : undefined}
      onclick={() => void goToSection("advanced")}>
      <Wrench size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Advanced")}
    </button>
  {/snippet}

  <div class="project-content">
    {#if section === "overview"}
      <section class="overview">
        <h2>{$ui("Project status")}</h2>
        <div class="status-row">
          {#if checkpointCurrent}<Check size={18} />{:else}<AlertTriangle size={18} />{/if}
          <div>
            <strong>{checkpointCurrent ? $ui("Checkpoint current") : $ui("Checkpoint needs attention")}</strong>
            <p>{checkpointDetail}</p>
          </div>
          <button type="button" class="text-action" onclick={() => goToSection("data")}>
            {$ui("Data & recovery")} <ChevronRight size={14} />
          </button>
        </div>
        <div class="status-row">
          {#if snapshotConflictCount}<AlertTriangle size={18} />{:else}<BookOpen size={18} />{/if}
          <div>
            <strong>{$ui("Snapshots")}</strong>
            <p>{snapshotDetail}</p>
          </div>
          <button type="button" class="quiet-button" onclick={() => goToSection("snapshots")}>
            {gitStatus?.repository === false ? $ui("Set up Snapshots") : $ui("Open Snapshots")}
          </button>
        </div>
        <h2>{$ui("Project details")}</h2>
        <dl class="project-identity">
          <div><dt>{$ui("Project folder")}</dt><dd>{summary.root}</dd></div>
          <div><dt>{$ui("Search index")}</dt><dd>{summary.indexStatus === "ready" ? $ui("Ready") : $ui(summary.indexStatus || "Unknown")}</dd></div>
          <div>
            <dt>{$ui("AI features")}</dt>
            <dd><button type="button" class="text-action" onclick={() => goToSection("ai")}>
              {summary.aiEnabled ? $ui("On") : $ui("Off")} <ChevronRight size={14} />
            </button></dd>
          </div>
          <div>
            <dt>{$ui("Theme pack")}</dt>
            <dd>
              <select
                aria-label={$ui("Project theme pack")}
                value={projectThemeValue()}
                onchange={(event) => onProjectThemePackChange?.(projectThemeFromValue(event.currentTarget.value))}>
                {#if missingPack}<option disabled value={projectThemeValue()}>{$ui("Unavailable")}</option>{/if}
                <option value="follow">{$ui("Follow application")}</option>
                <option value="builtin">{$ui("Default")}</option>
                {#each themePacks as pack (pack.pluginId + "/" + pack.themeId)}
                  <option value="{pack.pluginId}/{pack.themeId}">{pack.name}</option>
                {/each}
              </select>
            </dd>
          </div>
        </dl>
        <p>{$ui("The project theme applies only while this project is open.")}</p>
        {#if projectThemeError}<p class="error-copy" role="alert">{$nativeErrorText(projectThemeError)}</p>
        {:else if missingPack}<p role="status">{$ui("Theme pack unavailable. Using Default.")}</p>{/if}
      </section>
      {#if diagnostics.length > 0}
        <div class="diagnostic-callout" role="alert">
          <AlertTriangle size={17} strokeWidth={1.8} aria-hidden="true" />
          <div>
            <strong>{$ui("Project needs attention")}</strong>
            <p>{diagnostics[0]}</p>
          </div>
          <button type="button" class="quiet-button" onclick={() => void goToSection("advanced")}>{$ui("Review")}</button>
        </div>
      {/if}
    {:else if section === "data"}
      <div class="section-heading">
        <span class="heading-icon"><DatabaseBackup size={17} /></span>
        <div>
          <span class="kicker">{$ui("PORTABILITY")}</span>
          <h2>{$ui("Data & recovery")}</h2>
          <p>{$ui("Bring material in, take readable work out, and create explicit recovery copies.")}</p>
        </div>
      </div>
      <section class="operation-card">
        <div>
          <strong>{$ui("Import & export")}</strong>
          <p>{$ui("Import external material through a reviewed mapping, or export the whole project as Markdown.")}</p>
        </div>
        <div class="action-row">
          <button type="button" class="primary-button" onclick={onImportExternal}
            ><ImportIcon size={14} /> {$ui("Import material")}</button>
          <button
            type="button"
            class="quiet-button"
            disabled={actionBusy}
            onclick={() => void runAction(onExportMarkdown, "")}><Download size={14} /> {$ui("Export Markdown")}</button>
        </div>
      </section>
      <section class="operation-card">
        <div>
          <strong>{$ui("Backups")}</strong>
          <p>{$ui("A portable backup travels between Daena installations. A recovery backup is a local undo point.")}</p>
        </div>
        <div class="action-row">
          <button
            type="button"
            class="primary-button"
            disabled={actionBusy}
            onclick={() => void createPortableBackup()}><DatabaseZap size={14} /> {$ui("Create portable backup")}</button>
          <button type="button" class="quiet-button" disabled={actionBusy} onclick={() => void createRecoveryBackup()}
            ><Wrench size={14} /> {$ui("Create recovery backup")}</button>
        </div>
      </section>
      {#key summary.root}
        <ExtensionBackups {adminPlugins} {onOpenRecoveredProject} disabled={actionBusy} />
      {/key}
      <section class="operation-card">
        <div>
          <strong>{$ui("Restore a recovery backup")}</strong>
          <p>
            {$ui("Choose a verified recovery folder for this project containing recovery.json, index.sqlite and any referenced assets. Restore as a separate project to keep the current one intact, even if its attachments are damaged. To replace this project, resolve portable file conflicts first.")}
          </p>
        </div>
        <label class="path-field"
          ><span>{$ui("Recovery folder")}</span>
          <div>
            <input bind:value={recoveryPath} placeholder={$ui("Choose or paste a recovery backup folder")} /><button
              type="button"
              class="quiet-button"
              onclick={() => void pickRestorePath()}><FolderOpen size={14} /> {$ui("Browse")}</button>
          </div></label>
        <div class="action-row">
          <button
            type="button"
            class="quiet-button"
            disabled={actionBusy || !recoveryPath.trim()}
            onclick={() => void restoreRecoveryCopy()}>{$ui("Restore as separate project")}</button>
          <button
            type="button"
            class="danger-button"
            disabled={actionBusy || !recoveryPath.trim()}
            onclick={() => void restoreRecoveryBackup()}>{$ui("Restore recovery backup")}</button>
        </div>
      </section>
    {:else if section === "extensions"}
      {@render extensions()}
    {:else if section === "fields"}
      {@render fields()}
    {:else if section === "ai"}
      {@render ai()}
    {:else if section === "snapshots"}
      {@render snapshots()}
    {:else if section === "archive"}
      <ArchivedDocumentsPanel {typeLabel} onChanged={onArchiveChanged} onToast={onArchiveToast} />
    {:else}
      <div class="section-heading">
        <span class="heading-icon"><Wrench size={17} /></span>
        <div>
          <span class="kicker">{$ui("ADVANCED")}</span>
          <h2>{$ui("Diagnostics & maintenance")}</h2>
          <p>{$ui("Technical controls are kept here so everyday project work stays focused.")}</p>
        </div>
      </div>
      <section class="operation-card">
        <div>
          <strong>{$ui("Project diagnostics")}</strong>
          <p>{$ui("Runtime index: {0}. Portable checkpoint: {1}.", $ui(summary.indexStatus || "unknown"), $ui(summary.sync.state))}</p>
        </div>
        {#if diagnostics.length > 0}<ul class="diagnostic-list">
            {#each diagnostics as diagnostic}<li>{$nativeErrorText(diagnostic)}</li>{/each}
          </ul>{:else if !summary.sync.export_error}<p class="healthy-copy">
            <CircleCheck size={14} /> {$ui("No unresolved project diagnostics.")}
          </p>{/if}
        {#if summary.sync.export_error}<p class="error-copy">{summary.sync.export_error}</p>{/if}
        <div class="action-row">
          <button
            type="button"
            class="quiet-button"
            disabled={actionBusy}
            onclick={() => void runAction(onImportCheckpoint, "")}
            ><RefreshCw size={14} /> {$ui("Review portable files")}</button>
          <button
            type="button"
            class="quiet-button"
            disabled={actionBusy}
            onclick={() => void runAction(onRebuildIndex, "Search index rebuilt.")}
            ><DatabaseZap size={14} /> {$ui("Rebuild search index")}</button>
        </div>
      </section>
      <details class="raw-controls">
        <summary><FileCog size={15} /> {$ui("Developer fixtures")}</summary>
        <div>
          <p>{$ui("Replace project content with test data. To explore a separate copy, use Explore Eldermere on the launcher.")}</p>
          <button type="button" class="quiet-button" disabled={actionBusy} onclick={() => void seedExampleProject()}
            ><Sparkles size={14} /> {$ui("Add example world")}</button>
        </div>
      </details>
    {/if}

    {#if actionError}<div class="action-feedback error" role="alert">
        <AlertTriangle size={15} /> <span>{$nativeErrorText(actionError)}</span><button
          aria-label={$ui("Dismiss")}
          onclick={() => (actionError = "")}><X size={14} /></button>
      </div>{/if}
    {#if actionMessage}<div class="action-feedback success" role="status">
        <CircleCheck size={15} /> <span>{actionMessage}</span><button
          aria-label={$ui("Dismiss")}
          onclick={() => (actionMessage = "")}><X size={14} /></button>
      </div>{/if}
  </div>
</SettingsLayout>

<style>
.action-row,
.healthy-copy,
.action-feedback,
.path-field div,
.raw-controls summary {
  display: flex;
  align-items: center;
}
.kicker {
  color: var(--accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.1em;
}
.section-heading p,
.operation-card p,
.raw-controls p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12.5px;
  line-height: 1.5;
}
.nav-count {
  margin-left: auto;
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--surface) 20%, transparent);
  font-size: 10px;
}
.project-content {
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
}
.section-heading {
  display: flex;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.section-heading .heading-icon {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: 0 0 38px;
  border-radius: 10px;
  background: var(--surface-warm);
  color: var(--accent-dark);
}
.section-heading h2 {
  margin: 4px 0 6px;
  color: var(--ink);
  font: 600 19px var(--font-display);
}
.overview { font: var(--type-row); overflow-wrap: anywhere; }
.overview h2 { margin: 0; font: var(--type-section); }
.status-row + h2 { margin-top: 26px; }
.status-row {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px 13px;
  padding: 19px 0;
  border-bottom: 1px solid var(--line);
}
.status-row :global(svg) { color: var(--link-ink); }
.overview p, .project-identity dd {
  margin: 4px 0 0;
  font: var(--type-control);
  color: var(--secondary-ink);
}
.text-action {
  display: inline-flex;
  gap: 6px;
  align-items: center;
  min-height: var(--control-min-height);
  padding: 0;
  border: 0;
  background: none;
  color: var(--link-ink);
  font: var(--type-control);
  font-weight: 600;
  cursor: pointer;
}
.text-action:hover { text-decoration: underline; }
.project-identity { margin: 8px 0 12px; }
.project-identity > div {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 20px;
  justify-content: space-between;
  align-items: center;
  padding-block: 4px;
  min-height: 44px;
}
.project-identity dd { min-width: 0; max-width: 70%; margin: 0; text-align: end; }
.project-identity select {
  width: 180px;
  max-width: 100%;
  min-height: var(--control-min-height);
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  padding-inline: 10px;
  font: var(--type-control);
}
.overview .error-copy { color: var(--danger); }
.diagnostic-callout {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 13px;
  border: 1px solid var(--danger-line);
  border-radius: 10px;
  background: var(--danger-bg);
  color: var(--danger);
}
.diagnostic-callout div {
  flex: 1;
}
.diagnostic-callout p {
  margin: 3px 0 0;
  font-size: 12px;
}
.operation-card {
  display: grid;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-subtle);
}
.operation-card > div > strong {
  display: block;
  margin-bottom: 4px;
  color: var(--ink);
  font-size: 14px;
}
.action-row {
  flex-wrap: wrap;
  gap: 8px;
}
.danger-button {
  justify-self: start;
  border: 1px solid var(--danger-line);
  background: var(--danger-bg);
  color: var(--danger);
}
button:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}
button:focus-visible,
summary:focus-visible {
  outline: 3px solid var(--focus-ring);
  outline-offset: 2px;
}
.path-field {
  display: grid;
  gap: 6px;
  color: var(--ink-soft);
  font-size: 11px;
}
.path-field div {
  gap: 8px;
}
.path-field input {
  min-width: 0;
  flex: 1;
  padding: 9px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
}
.diagnostic-list {
  margin: 0;
  padding-left: 19px;
  color: var(--danger);
  font-size: 12px;
  line-height: 1.5;
}
.healthy-copy {
  gap: 6px;
  color: var(--success) !important;
}
.error-copy {
  color: var(--danger) !important;
}
.raw-controls {
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface-subtle);
}
.raw-controls summary {
  gap: 8px;
  padding: 13px 15px;
  color: var(--ink-soft);
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
}
.raw-controls > div {
  display: grid;
  gap: 10px;
  padding: 0 15px 15px;
}
.action-feedback {
  position: sticky;
  bottom: 14px;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: var(--shadow-md);
  font-size: 12px;
}
.action-feedback span {
  flex: 1;
}
.action-feedback button {
  display: grid;
  place-items: center;
  border: 0;
  background: transparent;
  color: currentColor;
  cursor: pointer;
}
.action-feedback.error {
  border-color: var(--danger-line);
  color: var(--danger);
}
.action-feedback.success {
  color: var(--success);
}
@container workbench (max-width: 540px) {
  .status-row { grid-template-columns: 18px minmax(0, 1fr); }
  .status-row button { grid-column: 2; justify-self: start; }
  .project-identity dd { max-width: 100%; text-align: start; }
}
</style>
