<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { onMount, type Snippet } from "svelte";
import {
  AlertTriangle,
  Archive,
  Boxes,
  ChevronLeft,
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
import { project } from "$lib/project/client";
import type { ProjectSection } from "$lib/modules/workspace";
import { confirmDialog } from "$lib/dialogs.svelte";
import { setSchemaEditorDiscardPrompt } from "$lib/schemaEditorGuard";
import ExtensionBackups from "$lib/plugins/ExtensionBackups.svelte";
import type { PluginAdminEntry } from "$lib/project/types";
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
  snapshotChangeCount = 0,
  snapshotConflictCount = 0,
  snapshotRepository = false,
  snapshotBranch = null,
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
  snapshotChangeCount?: number;
  snapshotConflictCount?: number;
  snapshotRepository?: boolean;
  snapshotBranch?: string | null;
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

const checkpointCurrent = $derived(!diagnostics.length && summary.sync.state === "clean" && !summary.sync.export_error);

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

<section class="project-center" aria-label={$ui("Project")}>
  <header class="project-header">
    <div class="header-left">
      <div class="header-icon"><Boxes size={18} strokeWidth={1.8} aria-hidden="true" /></div>
      <div>
        <span class="panel-kicker">{$ui("PROJECT")}</span>
        <h1>{summary.name}</h1>
        <p>{$ui("Manage this project's structure, portability, history, and extensions.")}</p>
      </div>
    </div>
    <button type="button" class="quiet-button header-back" onclick={() => void handleClose()}>
      <ChevronLeft size={14} strokeWidth={1.9} aria-hidden="true" /> {$ui("Back")} </button>
  </header>

  <div class="project-layout">
    <nav class="project-nav" aria-label={$ui("Project sections")}>
      <button
        aria-current={section === "overview" ? "page" : undefined}
        class:active={section === "overview"}
        onclick={() => void goToSection("overview")}>
        <Boxes size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Overview")}
      </button>
      <button
        aria-current={section === "data" ? "page" : undefined}
        class:active={section === "data"}
        onclick={() => void goToSection("data")}>
        <DatabaseBackup size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Data & recovery")}
      </button>
      <button
        aria-current={section === "extensions" ? "page" : undefined}
        class:active={section === "extensions"}
        onclick={() => void goToSection("extensions")}>
        <Puzzle size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Extensions")}
      </button>
      <button
        aria-current={section === "fields" ? "page" : undefined}
        class:active={section === "fields"}
        onclick={() => void goToSection("fields")}>
        <SlidersHorizontal size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Fields & Types")}
      </button>
      <button
        aria-current={section === "ai" ? "page" : undefined}
        class:active={section === "ai"}
        onclick={() => void goToSection("ai")}>
        <Sparkles size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("AI")}
      </button>
      <button
        aria-current={section === "snapshots" ? "page" : undefined}
        class:active={section === "snapshots"}
        onclick={() => void goToSection("snapshots")}>
        <GitBranch size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Snapshots")}
        {#if snapshotConflictCount || snapshotChangeCount}<span class="nav-count">{snapshotConflictCount || snapshotChangeCount}</span>{/if}
      </button>
      <button
        aria-current={section === "archive" ? "page" : undefined}
        class:active={section === "archive"}
        onclick={() => void goToSection("archive")}>
        <Archive size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Archive")}
        {#if archivedCount > 0}<span class="nav-count">{archivedCount}</span>{/if}
      </button>
      <div class="nav-separator"></div>
      <button
        aria-current={section === "advanced" ? "page" : undefined}
        class:active={section === "advanced"}
        onclick={() => void goToSection("advanced")}>
        <Wrench size={14} strokeWidth={1.8} aria-hidden="true" /> {$ui("Advanced")}
      </button>
    </nav>

    <div class="project-panel">
      {#if section === "overview"}
        <div class="panel-hero">
          <div class="hero-icon"><Boxes size={18} strokeWidth={1.8} aria-hidden="true" /></div>
          <div class="hero-copy">
            <span class="kicker">{$ui("PROJECT CENTER")}</span>
            <strong>{$ui("One home for this project")}</strong>
            <p>{$ui("Import, recovery, Fields & Types, extensions, Snapshots, and diagnostics live here.")}</p>
          </div>
        </div>
        <div class="status-grid" aria-label={$ui("Project status summary")}>
          <button type="button" onclick={() => void goToSection("data")}>
            <span class:ok={checkpointCurrent} class:error={Boolean(summary.sync.export_error)} class="status-icon">
              {#if summary.sync.export_error}<AlertTriangle size={17} />{:else}<CircleCheck size={17} />{/if}
            </span>
            <span
              ><strong>{checkpointCurrent ? $ui("Checkpoint current") : $ui("Checkpoint needs attention")}</strong><small>
                {summary.sync.export_error ??
                  diagnostics[0] ??
                  (summary.sync.dirty_count > 0
                    ? $ui(summary.sync.dirty_count === 1 ? "{0} portable change pending" : "{0} portable changes pending", summary.sync.dirty_count)
                    : $ui("Portable project files are up to date"))}
              </small></span>
          </button>
          <button type="button" onclick={() => void goToSection("snapshots")}>
            <span class="status-icon"><GitBranch size={17} /></span>
            <span
              ><strong>{snapshotConflictCount
                  ? $ui(snapshotConflictCount === 1 ? "{0} snapshot conflict" : "{0} snapshot conflicts", snapshotConflictCount)
                  : $ui(snapshotChangeCount === 1 ? "{0} snapshot-ready change" : "{0} snapshot-ready changes", snapshotChangeCount)}</strong><small>
                {snapshotRepository ? snapshotBranch || $ui("Detached history") : $ui("Set up Snapshots for this project")}
              </small></span>
          </button>
          <button type="button" onclick={() => void goToSection("extensions")}>
            <span class="status-icon"><Puzzle size={17} /></span>
            <span><strong>{$ui("Extensions")}</strong><small>{$ui("Install, enable, update, or review capabilities")}</small></span>
          </button>
          <button type="button" onclick={() => void goToSection("fields")}>
            <span class="status-icon"><SlidersHorizontal size={17} /></span>
            <span
              ><strong>{$ui("Fields & Types")}</strong><small
                >{$ui("Shape project-specific authoring without editing packages")}</small
              ></span>
          </button>
          {#if archivedCount > 0}
            <button type="button" onclick={() => void goToSection("archive")}>
              <span class="status-icon"><Archive size={17} /></span>
              <span
                ><strong>{$ui(archivedCount === 1 ? "{0} archived entry" : "{0} archived entries", archivedCount)}</strong><small
                  >{$ui("Restore or permanently delete archived work")}</small
                ></span>
            </button>
          {/if}
        </div>
        <div class="project-identity">
          <div><span>{$ui("Project folder")}</span><strong title={summary.root}>{summary.root}</strong></div>
          <div><span>{$ui("Search index")}</span><strong>{$ui(summary.indexStatus || "Unknown")}</strong></div>
          <div>
            <span>{$ui("AI features")}</span><button type="button" class="quiet-button" onclick={() => void goToSection("ai")}
              >{summary.aiEnabled ? $ui("Enabled") : $ui("Off")}</button>
          </div>
          <div>
            <span>{$ui("Theme pack")}</span>
            <select
              aria-label={$ui("Project theme pack")}
              value={projectThemeValue()}
              onchange={(event) => onProjectThemePackChange?.(projectThemeFromValue(event.currentTarget.value))}>
              <option value="follow">{$ui("Follow application")}</option>
              <option value="builtin">{$ui("Default")}</option>
              {#each themePacks as pack (pack.pluginId + "/" + pack.themeId)}
                <option value="{pack.pluginId}/{pack.themeId}">{pack.name}</option>
              {/each}
            </select>
            <small>{$ui("Applies only while this project is open. The welcome screen keeps the application pack.")}</small>
            {#if projectThemeError}<small class="error-copy">{$nativeErrorText(projectThemeError)}</small>{/if}
          </div>
        </div>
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
  </div>
</section>

<style>
.project-center {
  display: flex;
  flex-direction: column;
  min-height: calc(100vh - var(--shell-topbar-height, 44px));
  padding: 28px 32px 40px;
  background: var(--canvas);
}
.project-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 22px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.header-left,
.action-row,
.healthy-copy,
.action-feedback,
.path-field div,
.raw-controls summary {
  display: flex;
  align-items: center;
}
.header-left {
  gap: 14px;
  align-items: flex-start;
}
.header-icon,
.hero-icon {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  flex: 0 0 40px;
  border-radius: 11px;
  background: var(--accent-dark);
  color: var(--on-accent);
}
.panel-kicker,
.kicker {
  color: var(--accent);
  font-size: 10px;
  font-weight: 800;
  letter-spacing: 0.1em;
}
.project-header h1 {
  margin: 2px 0 6px;
  color: var(--ink);
  font: 600 22px/1.1 var(--font-display);
}
.project-header p,
.hero-copy p,
.section-heading p,
.operation-card p,
.raw-controls p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12.5px;
  line-height: 1.5;
}
.header-back {
  border-radius: 999px;
}
.project-layout {
  display: grid;
  grid-template-columns: 210px minmax(0, 1fr);
  gap: 22px;
  align-items: start;
}
.project-nav {
  position: sticky;
  top: 16px;
  display: grid;
  gap: 5px;
  padding: 6px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface-subtle);
}
.project-nav button {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 10px 12px;
  border: 1px solid transparent;
  border-radius: 9px;
  background: transparent;
  color: var(--ink-soft);
  font-size: 13px;
  font-weight: 600;
  text-align: left;
  cursor: pointer;
}
.project-nav button:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 1px;
}
.project-nav button:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
.project-nav button.active {
  border-color: var(--accent-dark);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.nav-count {
  margin-left: auto;
  padding: 1px 6px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--surface) 20%, transparent);
  font-size: 10px;
}
.nav-separator {
  height: 1px;
  margin: 3px 6px;
  background: var(--line);
}
.project-panel {
  min-width: 0;
  display: grid;
  gap: 18px;
  padding: 22px 24px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
.panel-hero,
.section-heading {
  display: flex;
  gap: 14px;
  padding: 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
}
.hero-copy strong {
  display: block;
  margin: 4px 0 7px;
  color: var(--ink);
  font: 600 18px var(--font-display);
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
.status-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.status-grid button {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 11px;
  background: var(--surface);
  color: var(--ink);
  text-align: left;
  cursor: pointer;
}
.status-grid button:hover {
  border-color: var(--accent-soft);
  background: var(--surface-muted);
}
.status-grid button > span:last-child {
  min-width: 0;
  display: grid;
  gap: 3px;
}
.status-grid small {
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.4;
}
.status-icon {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  flex: 0 0 34px;
  border-radius: 9px;
  background: var(--surface-warm);
  color: var(--ink-muted);
}
.status-icon.ok {
  background: var(--theme-success-bg, var(--accent-bg));
  color: var(--success);
}
.status-icon.error {
  background: var(--danger-bg);
  color: var(--danger);
}
.project-identity {
  display: grid;
  grid-template-columns: 2fr 1fr 1fr;
  border: 1px solid var(--line);
  border-radius: 11px;
  overflow: hidden;
}
.project-identity > div {
  min-width: 0;
  display: grid;
  gap: 4px;
  padding: 13px 15px;
}
.project-identity > div + div {
  border-left: 1px solid var(--line);
}
.project-identity select {
  justify-self: end;
  max-width: 220px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  font-size: 12px;
  padding: 6px 8px;
}
.project-identity small {
  grid-column: 1 / -1;
  color: var(--ink-soft);
  font-size: 11px;
}
.project-identity span {
  color: var(--ink-faint);
  font-size: 10px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
}
.project-identity strong {
  overflow: hidden;
  color: var(--ink-soft);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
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
.primary-button,
.quiet-button,
.danger-button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
}
.primary-button {
  border: 1px solid var(--accent-dark);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.quiet-button {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-soft);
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
@container workbench (max-width: 900px) {
  .project-center {
    padding: 18px 16px 28px;
  }
  .project-layout {
    grid-template-columns: minmax(0, 1fr);
  }
  .project-nav {
    position: static;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .nav-separator {
    display: none;
  }
  .project-panel {
    padding: 16px;
  }
  .status-grid,
  .project-identity {
    grid-template-columns: 1fr;
  }
  .project-identity > div + div {
    border-top: 1px solid var(--line);
    border-left: 0;
  }
  .project-header {
    align-items: flex-start;
  }
  .project-header p {
    display: none;
  }
}
@media (max-height: 600px) {
  @container workbench (max-width: 900px) {
    .project-header {
      padding: 8px 12px;
      margin-bottom: 10px;
    }
    .project-layout {
      gap: 10px;
    }
    .project-nav {
      display: flex;
      overflow-x: auto;
    }
    .project-nav button {
      flex: none;
      width: auto;
      white-space: nowrap;
    }
  }
}
@container workbench (max-width: 440px) {
  .project-center,
  .project-panel {
    padding: 10px;
  }
  .project-nav button {
    padding: 8px 4px;
    overflow-wrap: anywhere;
  }
  .project-nav button :global(svg) {
    display: none;
  }
  .project-header {
    flex-wrap: wrap;
  }
}
</style>
