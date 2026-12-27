<script module lang="ts">
import type { Entity, EntityTypeColor, IconRef } from "$lib/project/client";

interface HomeIcon {
  icon: IconRef;
  iconColor: EntityTypeColor;
  pluginId: string | null;
}

export interface HomeCreation {
  shortcuts: (HomeIcon & { key: string; label: string; description: string })[];
  hasTemplates: boolean;
  canLinkPerson: boolean;
}
</script>

<script lang="ts">
import { tick } from "svelte";
import {
  ArrowRight, CalendarRange, Castle, ChevronDown, ChevronRight, Columns2,
  Languages, Layers, Library, Map as MapIcon, Pencil,
} from "@lucide/svelte";
import { messages } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import type { WorkspaceSection } from "$lib/modules/workspace";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";

interface ProjectHomeWorkspace {
  section: WorkspaceSection;
  title: string;
  description: string;
  count: number;
}

interface ProjectHomeRecent extends HomeIcon {
  entity: Entity;
  typeLabel: string;
  updatedLabel: string;
  openLabel: string;
  available: boolean;
}

let {
  projectName,
  isMac,
  creation,
  diagnostic,
  missingExtensions,
  activeEntityCount,
  snapshotChangeCount,
  workspaces,
  recents,
  onNewEntry,
  onCreate,
  onReview,
  onSnapshots,
  onProjectCenter,
  onExtensions,
  onOpenWorkspace,
  onOpenEntity,
}: {
  projectName: string;
  isMac: boolean;
  creation: HomeCreation;
  diagnostic: string;
  missingExtensions: boolean;
  activeEntityCount: number;
  snapshotChangeCount: number;
  workspaces: ProjectHomeWorkspace[];
  recents: ProjectHomeRecent[];
  onNewEntry: (event: MouseEvent) => void;
  onCreate: (key: string) => void;
  onReview: () => void;
  onSnapshots: () => void;
  onProjectCenter: () => void;
  onExtensions: () => void;
  onOpenWorkspace: (section: WorkspaceSection) => void;
  onOpenEntity: (entity: Entity, intent: OpenIntent) => void;
} = $props();

const id = $props.id();
const latest = $derived(recents[0]);
const empty = $derived(!activeEntityCount);
const sectionIcons = {
  lore: Library, timeline: CalendarRange, writing: Pencil,
  language: Languages, houses: Castle, maps: MapIcon,
};
let browsing = $state(false);
let directory = $state<HTMLElement>();

async function toggleWorkspaces() {
  browsing = !browsing;
  await tick();
  if (browsing) directory?.scrollIntoView({ block: "nearest" });
}

function open(recent: ProjectHomeRecent, event: MouseEvent) {
  if (event.button !== 0 && event.button !== 1) return;
  event.preventDefault();
  if (recent.available) onOpenEntity(recent.entity, openIntent(event, isMac));
  else onExtensions();
}
</script>

{#snippet glyph(item: HomeIcon, size: number)}
  <EntityGlyph icon={item.icon} iconColor={item.iconColor} pluginId={item.pluginId} {size} box={size} />
{/snippet}

<section class="project-home" class:empty aria-labelledby="{id}-title">
  <header>
    <h1 id="{id}-title">{projectName}</h1>
    <div class="project-actions">
      <button type="button" class="text-action" onclick={onProjectCenter}>{$ui("Project settings")}</button>
      <span aria-hidden="true">·</span>
      <button type="button" class="text-action" onclick={onSnapshots}>{$messages.workspace.snapshots}</button>
    </div>
  </header>

  {#if diagnostic}
    <div class="notice" role="alert">
      <span>{diagnostic}</span>
      <button type="button" class="quiet-button" onclick={onReview}>{$ui("Review portable files")}</button>
    </div>
  {/if}
  {#if missingExtensions}
    <div class="notice" role="status">
      <span>{$ui("Missing extensions")}</span>
      <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
    </div>
  {/if}

  {#if latest}
    <section class="continue" aria-labelledby="{id}-continue">
      <h2 id="{id}-continue">{$ui("Continue working")}</h2>
      <div class="featured">
        <div class="identity">
          {@render glyph(latest, 22)}
          <div id="{id}-latest">
            <strong>{latest.entity.name}</strong>
            <div class="metadata">
              <span>{latest.typeLabel}</span>
              <span aria-hidden="true">·</span>
              <span>{$ui("Updated {0}", latest.updatedLabel)}</span>
            </div>
          </div>
        </div>
        {#if latest.available}
          <div class="entry-actions">
            <button
              type="button"
              class="text-action"
              aria-describedby="{id}-latest"
              onclick={() => onOpenEntity(latest.entity, "side")}>
              <Columns2 size={14} aria-hidden="true" /> {$ui("Open to the side")}
            </button>
            <button
              type="button"
              class="primary-button"
              aria-describedby="{id}-latest"
              onclick={(event) => open(latest, event)}
              onauxclick={(event) => open(latest, event)}>
              {latest.openLabel} <ArrowRight size={14} aria-hidden="true" />
            </button>
          </div>
        {:else}
          <div class="entry-actions">
            <span>{$ui("Workspace unavailable")}</span>
            <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
          </div>
        {/if}
      </div>
    </section>
  {/if}

  <section class="start" aria-labelledby="{id}-start">
    {#if creation.hasTemplates}
      <h2 id="{id}-start">{empty ? $ui("Where would you like to begin?") : $ui("Start something new")}</h2>
      {#if empty && creation.canLinkPerson}
        <p>{$ui("Link a character to your draft by typing @ and their name.")}</p>
      {/if}
      <div class="rows">
        {#each creation.shortcuts as shortcut (shortcut.key)}
          <button
            type="button"
            class="row shortcut"
            onclick={(event) => {
              event.currentTarget.focus();
              onCreate(shortcut.key);
            }}>
            {@render glyph(shortcut, 18)}
            <strong>{shortcut.label}</strong>
            <span>{shortcut.description}</span>
            <ChevronRight size={14} aria-hidden="true" />
          </button>
        {/each}
        <button type="button" class="row shortcut" onclick={onNewEntry}>
          <Layers size={18} aria-hidden="true" />
          <strong>{$ui("All templates")}</strong>
          <span>{creation.shortcuts.length
            ? $ui("Browse the other entry types in this project.")
            : $ui("Browse the entry types in this project.")}</span>
          <ChevronRight size={14} aria-hidden="true" />
        </button>
      </div>
    {:else}
      <h2 id="{id}-start">{workspaces.length ? $ui("No templates available") : $messages.workspace.noWorkspaces}</h2>
      <p>{workspaces.length ? $ui("Enable a module with a creation template to get started.") : $messages.workspace.enableWorkspace}</p>
      <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
    {/if}
  </section>

  {#if recents.length > 1}
    <section class="edits" aria-labelledby="{id}-edits">
      <h2 id="{id}-edits">{$ui("Recent edits")}</h2>
      <div class="rows">
        {#each recents.slice(1) as recent (recent.entity.id)}
          <button
            type="button"
            class="row recent"
            onclick={(event) => open(recent, event)}
            onauxclick={(event) => open(recent, event)}>
            {@render glyph(recent, 16)}
            <strong>{recent.entity.name}</strong>
            <span>{recent.typeLabel}</span>
            {#if recent.available}
              <span class="date">{recent.updatedLabel}</span>
            {:else}
              <span class="recovery" title={$ui("Workspace unavailable")}>{$messages.workspace.openExtensions}</span>
            {/if}
            <ChevronRight size={14} aria-hidden="true" />
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if activeEntityCount || workspaces.length || snapshotChangeCount}
    <footer>
      <div class="counts" role="group" aria-label={$messages.workspace.projectSummary}>
        {#if activeEntityCount}
          <span>{activeEntityCount === 1 ? $ui("{0} active entry", activeEntityCount) : $ui("{0} active entries", activeEntityCount)}</span>
        {/if}
        {#if workspaces.length}
          <span>{workspaces.length === 1 ? $ui("{0} workspace", workspaces.length) : $ui("{0} workspaces", workspaces.length)}</span>
        {/if}
        {#if snapshotChangeCount}
          <span>{snapshotChangeCount === 1 ? $ui("{0} snapshot-ready change", snapshotChangeCount) : $ui("{0} snapshot-ready changes", snapshotChangeCount)}</span>
        {/if}
      </div>
      {#if workspaces.length}
        <button
          type="button"
          class="text-action"
          aria-expanded={browsing}
          aria-controls="{id}-workspaces"
          onclick={toggleWorkspaces}>
          {$ui("Browse workspaces")}
          {#if browsing}<ChevronDown size={14} aria-hidden="true" />{:else}<ChevronRight size={14} aria-hidden="true" />{/if}
        </button>
      {/if}
    </footer>
  {/if}
  {#if workspaces.length}
    <div class="rows" id="{id}-workspaces" bind:this={directory} hidden={!browsing}>
      {#each workspaces as workspace (workspace.section)}
        {@const Icon = sectionIcons[workspace.section]}
        <button type="button" class="row workspace" onclick={() => onOpenWorkspace(workspace.section)}>
          <Icon size={18} aria-hidden="true" />
          <strong>{workspace.title}</strong>
          <span>{workspace.description}</span>
          <span class="count">{workspace.count || ""}</span>
          <ChevronRight size={14} aria-hidden="true" />
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
.project-home {
  --section-gap: 24px;
  --shortcut-height: 50px;
  width: min(940px, calc(100% - 80px));
  margin-inline: auto;
  padding-block: 48px 24px;
  color: var(--ink);
  font: var(--type-control);
  overflow-wrap: anywhere;
}
header, .project-actions, .notice, .featured, .identity, .metadata, .entry-actions, footer, .counts, .text-action {
  display: flex;
  align-items: center;
  gap: 8px 12px;
}
header, .notice, .featured, footer {
  justify-content: space-between;
  gap: 12px 24px;
}
header, .notice, .metadata, .entry-actions, footer, .counts {
  flex-wrap: wrap;
}
header {
  padding-bottom: 22px;
  border-bottom: 1px solid var(--line);
}
h1, h2, p { margin: 0; }
h1 {
  font: var(--type-project);
  letter-spacing: -0.035em;
}
h2 {
  font: var(--type-section);
  font-size: 1.5rem;
  letter-spacing: -0.025em;
}
.project-actions, .metadata, .entry-actions, p, footer, .row {
  color: var(--secondary-ink);
}
.text-action, .row {
  min-height: var(--control-min-height);
  padding: 0;
  border: 0;
  background: transparent;
  font: var(--type-control);
  cursor: pointer;
}
.text-action {
  gap: 7px;
  color: var(--link-ink);
  font-weight: 600;
}
.project-actions button { color: inherit; font-weight: 400; }
.metadata, .counts, .row span { font-weight: 400; }
.metadata, .date { font-variant-numeric: tabular-nums; }
.text-action:hover { text-decoration: underline; text-underline-offset: 3px; }
.notice {
  margin-top: 16px;
  padding: 10px 14px;
  border: 1px solid var(--warning-line);
  border-radius: var(--control-radius);
  background: var(--warning-bg);
  color: var(--warning);
}
.notice span { flex: 1 1 320px; }
.continue, .start, .edits {
  margin-top: var(--section-gap);
}
.continue {
  padding-bottom: 16px;
  border-bottom: 1px solid var(--line);
}
.featured { margin-top: 12px; }
.identity { min-width: 0; gap: 16px; }
.identity strong {
  font: var(--type-row);
  font-size: 1.0625rem;
  font-weight: 650;
}
.metadata { margin-top: 2px; gap: 2px 10px; }
.entry-actions { min-width: 0; justify-content: flex-end; column-gap: 20px; }
.entry-actions > button { max-width: 100%; }
.entry-actions :global(svg) { flex: none; }
.start p {
  margin-block: 10px 18px;
  font: var(--type-row);
  font-weight: 400;
}
.rows {
  margin-top: 10px;
  border-top: 1px solid var(--line);
}
.row {
  display: grid;
  grid-template-columns: 18px minmax(0, 31%) minmax(0, 1fr) 14px;
  align-items: center;
  gap: 3px 12px;
  width: 100%;
  min-height: max(var(--shortcut-height), var(--row-min-height));
  padding-block: 6px;
  border-bottom: 1px solid var(--line);
  text-align: start;
}
.row strong {
  color: var(--ink);
  font: var(--type-row);
  font-weight: 600;
}
.row:hover, .row:focus-visible { background: var(--selection-bg); }
.row:focus-visible { outline-offset: -2px; }
.project-home :global(.entity-glyph) { background: transparent; }
.edits h2 { font: var(--type-section); }
.recent {
  grid-template-columns: 16px minmax(0, 1fr) minmax(0, 20%) minmax(0, max(12%, 7.5rem)) 14px;
  min-height: var(--row-min-height);
}
.date, .count, .recovery { text-align: end; }
.recovery { color: var(--link-ink); }
footer { margin-top: 16px; }
.counts { gap: 4px 10px; }
.counts span + span::before { content: "·"; margin-inline-end: 10px; }
.workspace {
  grid-template-columns: 18px minmax(0, 25%) minmax(0, 1fr) auto 14px;
}
@media (max-height: 875px) {
  .project-home {
    --section-gap: 20px;
    --shortcut-height: 46px;
    padding-block: 40px 16px;
  }
}
@media (max-height: 830px) {
  .project-home {
    --section-gap: 18px;
    --shortcut-height: 44px;
    padding-top: 36px;
  }
  header { padding-bottom: 15px; }
  .continue { padding-bottom: 12px; }
  .featured { margin-top: 8px; }
  footer { margin-top: 10px; }
}
.project-home.empty {
  --shortcut-height: 63px;
  padding-top: 54px;
}
.empty header { padding-bottom: 25px; }
.empty .start { margin-top: 58px; }
.empty h2 { font: var(--type-subject); }
.empty .start .rows { margin-top: 36px; }
.empty footer { margin-top: 72px; }
@container workbench (max-width: 780px) {
  .project-home, .project-home.empty {
    width: calc(100% - 40px);
    padding-top: 24px;
  }
  .featured { flex-direction: column; align-items: start; }
  .entry-actions { justify-content: flex-start; }
  .recent { grid-template-columns: 16px minmax(0, 1fr) minmax(0, 22%) minmax(0, 22%) 14px; }
  .empty .start, .empty footer { margin-top: 32px; }
  .empty .start .rows { margin-top: 24px; }
}
@container workbench (max-width: 620px) {
  .row {
    grid-template-columns: 18px minmax(0, 1fr) auto 14px;
    padding-block: 10px;
  }
  .row strong { grid-column: 2 / 4; }
  .row > span { grid-row: 2; grid-column: 2; }
  .row > .date, .row > .count, .row > .recovery { grid-column: 3; }
  .row > :global(svg:last-child) { grid-column: 4; grid-row: 1 / 3; }
  .shortcut > span { grid-column: 2 / 4; }
}
</style>
