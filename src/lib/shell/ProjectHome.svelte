<script module lang="ts">
import type { Entity, EntityTypeColor, IconRef } from "$lib/project/client";

interface HomeIcon {
  icon: IconRef;
  iconColor: EntityTypeColor;
  pluginId: string | null;
}

export interface Target {
  name: string;
  label: string;
  description: string;
  glyph?: HomeIcon;
  symbol?: typeof import("@lucide/svelte").Layers;
  entity?: Entity;
  workspace?: WorkspaceSection;
  action?: () => void;
}

type Template = HomeIcon & Target & { key: string; group: string };

export interface HomeCreation {
  templates: Template[];
  shortcuts: Template[];
  hasTemplates: boolean;
  canLinkPerson: boolean;
}
</script>

<script lang="ts">
import { tick, untrack } from "svelte";
import {
  ArrowRight,
  Boxes,
  Settings,
  History,
  CalendarRange,
  Castle,
  ChevronDown,
  ChevronRight,
  Columns2,
  Languages,
  Layers,
  Library,
  Eye,
  SlidersHorizontal,
  SquarePen,
  Map as MapIcon,
  Pencil,
} from "@lucide/svelte";
import { messages } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import type { AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery";
import type { WorkspaceSection } from "$lib/modules/workspace";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";

import EntityIcon from "$lib/entity-icons/EntityIcon.svelte";
import { draftLeaveDialog } from "$lib/dialogs.svelte";
import HomeEditor from "./home/HomeEditor.svelte";
import {
  defaultHome,
  homeActivity,
  homeKey,
  readHome,
  saveHome,
  type Destination,
  type HomeLayout,
  type HomeSection,
} from "./home/layout";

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
  root,
  projectName,
  isMac,
  creation,
  diagnostic,
  missingExtensions,
  activeEntityCount,
  snapshotChangeCount,
  workspaces,
  search,
  entryById,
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
  root: string;
  projectName: string;
  isMac: boolean;
  creation: HomeCreation;
  diagnostic: string;
  missingExtensions: boolean;
  activeEntityCount: number;
  snapshotChangeCount: number;
  workspaces: ProjectHomeWorkspace[];
  search: AsyncEntitySearchFn;
  entryById: (key: string) => (HomeIcon & { entity: Entity; typeLabel: string }) | undefined;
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
let saved = $state.raw(untrack(() => readHome(root)));
let draft = $state<HomeLayout>();
let initialLayout = "";
let expected: string | null | undefined;
let failure = $state("");
let opener = $state<HTMLButtonElement>();
let editor = $state<HomeEditor>();
const layout = $derived(draft ?? saved.layout ?? defaultHome(creation.shortcuts.map((s) => s.key)));
const activity = $derived(homeActivity(layout, recents));
const latest = $derived(activity.latest);
const templates = $derived(new Map(creation.templates.map((t) => [t.key, t])));

function reload(event: StorageEvent) {
  if (!event.key || event.key === homeKey(root)) saved = readHome(root);
}

function customize() {
  expected = saved.raw;
  draft = $state.snapshot(layout);
  initialLayout = JSON.stringify(draft);
  failure = "";
}

function showDialog(node: HTMLDialogElement) {
  const parent = node.parentElement!;
  function position() {
    const rect = parent.getBoundingClientRect();
    node.style.left = rect.left + "px";
    node.style.width = rect.width + "px";
  }
  const observer = new ResizeObserver(position);
  observer.observe(parent);
  position();
  node.showModal();
  node.querySelector<HTMLElement>(".home-editor h2")?.focus();
  return () => {
    observer.disconnect();
    node.close();
  };
}

export async function requestClose() {
  if (!draft) return true;
  if (JSON.stringify(draft) !== initialLayout) {
    const choice = await draftLeaveDialog({
      title: $ui("Unsaved changes · {0}", $ui("Customize Home")),
      message: $ui("Discarding removes your unsaved layout and note edits."),
      discardLabel: $ui("Discard changes"),
      saveLabel: $ui("Save layout"),
    });
    if (!choice) return false;
    if (choice === "save") {
      save();
      return !draft;
    }
  }
  await cancel();
  return true;
}

async function cancel() {
  draft = undefined;
  await tick();
  opener?.focus();
}

function save() {
  if (!draft) return;
  const result = saveHome(root, expected, draft);
  if (result) {
    failure =
      result === "conflict"
        ? $ui("The saved layout changed. Cancel to load it, then reapply your changes.")
        : $ui("Couldn’t save this layout on this device. Your changes are still here.");
    saved = readHome(root);
    return;
  }
  // The browser sends storage events to other windows only. Refresh sibling Home panes too.
  window.dispatchEvent(new StorageEvent("storage", { key: homeKey(root) }));
  void cancel();
}

function heading(s: HomeSection): string {
  if (s.title?.trim()) return s.title.trim();
  if (s.kind === "continue") return $ui("Continue working");
  if (s.kind === "recent") return $ui("Recent edits");
  if (s.kind === "buttons") return $ui("Custom buttons");
  if (s.kind === "note") return $ui("Project note");
  if (s.id === "start") return empty ? $ui("Where would you like to begin?") : $ui("Start something new");
  return $ui("Template list");
}

const actions = $derived([
  { key: "project", name: $ui("Project settings"), symbol: Settings, action: onProjectCenter },
  { key: "snapshots", name: $messages.workspace.snapshots, symbol: History, action: onSnapshots },
  { key: "extensions", name: $messages.workspace.openExtensions, symbol: Boxes, action: onExtensions },
]);
const choices = $derived([
  {
    kind: "workspace" as const,
    label: $ui("Workspace"),
    options: workspaces.map((w) => ({ key: w.section, name: w.title })),
  },
  {
    kind: "template" as const,
    label: $ui("Templates"),
    options: creation.templates.map((t) => ({ key: t.key, name: t.group + " · " + t.label })),
  },
  { kind: "action" as const, label: $ui("Project actions"), options: actions },
]);

function resolve(item: Destination): Target | undefined {
  if (item.kind === "gallery" && creation.hasTemplates) {
    const name = $ui("All templates");
    return { name, label: name, description: $ui("Browse the entry types in this project.") };
  }
  if (item.kind === "workspace") {
    const workspace = workspaces.find((w) => w.section === item.key);
    if (workspace)
      return {
        label: workspace.title,
        name: workspace.title,
        description: workspace.description,
        symbol: sectionIcons[workspace.section],
        workspace: workspace.section,
      };
  } else if (item.kind === "action") {
    const action = actions.find((a) => a.key === item.key);
    if (action) return { ...action, label: action.name, description: action.name };
  } else if (item.kind === "entry") {
    const entry = entryById(item.key);
    if (entry)
      return {
        label: entry.entity.name,
        name: entry.entity.name,
        description: entry.typeLabel,
        glyph: entry,
        entity: entry.entity,
      };
  }
  const template = item.kind === "template" && templates.get(item.key);
  if (template) return { ...template, glyph: template };
}

function activate(item: Destination, event: MouseEvent) {
  const target = resolve(item);
  if (draft || !target || (event.button !== 0 && (!target.entity || event.button !== 1))) return;
  event.preventDefault();
  (event.currentTarget as HTMLButtonElement).focus();
  if (item.kind === "gallery") onNewEntry(event);
  else if (item.kind === "template") onCreate(item.key);
  else if (target.entity) onOpenEntity(target.entity, openIntent(event, isMac));
  else if (target.workspace) onOpenWorkspace(target.workspace);
  else target.action?.();
}
const empty = $derived(!activeEntityCount);
const sectionIcons = {
  lore: Library,
  timeline: CalendarRange,
  writing: Pencil,
  language: Languages,
  houses: Castle,
  maps: MapIcon,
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

<svelte:window onstorage={reload} />

{#snippet itemGlyph(item: Destination, target: Target | undefined)}
  {#if item.icon}<EntityIcon icon={{ kind: "catalog", id: item.icon }} size={18} />
  {:else if target?.glyph}{@render glyph(target.glyph, 18)}
  {:else if target?.symbol}
    {@const SymbolIcon = target.symbol}
    <SymbolIcon size={18} aria-hidden="true" />
  {:else}<Layers size={18} aria-hidden="true" />{/if}
{/snippet}

{#snippet sectionHeading(section: HomeSection)}
  <h2 id="{id}-{section.id}">
    {#if section.icon}<EntityIcon icon={{ kind: "catalog", id: section.icon }} />{/if}
    {heading(section)}
    {#if draft}
      <button
        class="text-action"
        type="button"
        aria-label={$ui("Edit {0}", heading(section))}
        onclick={() => editor?.edit(section)}><SquarePen size={15} /></button>
    {/if}
  </h2>
{/snippet}

{#snippet page()}
  <section class="project-home" class:empty aria-labelledby="{id}-title">
    <header>
      <h1 id="{id}-title">{projectName}</h1>
      <div class="project-actions" inert={!!draft}>
        <button type="button" class="text-action" onclick={onProjectCenter}>{$ui("Project settings")}</button>
        <span aria-hidden="true">·</span>
        <button type="button" class="text-action" onclick={onSnapshots}>{$messages.workspace.snapshots}</button>
        {#if draft}
          <span class="preview-label"><Eye size={15} /> {$ui("Live preview")}</span>
        {:else}
          <button type="button" class="quiet-button customize" bind:this={opener} onclick={customize}>
            <SlidersHorizontal size={15} aria-hidden="true" />
            {$ui("Customize Home")}
          </button>
        {/if}
      </div>
    </header>

    {#if saved.issue}
      <div class="notice" inert={!!draft} role="alert">
        {saved.issue === "invalid"
          ? $ui("This layout couldn’t be read. Saving a new layout will replace it on this device.")
          : $ui("Home couldn’t read your layout on this device.")}
      </div>
    {/if}
    {#if diagnostic}
      <div class="notice" inert={!!draft} role="alert">
        <span>{diagnostic}</span>
        <button type="button" class="quiet-button" onclick={onReview}>{$ui("Review portable files")}</button>
      </div>
    {/if}
    {#if missingExtensions}
      <div class="notice" inert={!!draft} role="status">
        <span>{$ui("Missing extensions")}</span>
        <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
      </div>
    {/if}

    {#each layout.sections.filter((s) => s.visible) as section (section.id)}
      {#if section.kind === "continue" && latest}
        <section class="continue" aria-labelledby="{id}-continue">
          {@render sectionHeading(section)}
          <div class="featured" inert={!!draft}>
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
                  <Columns2 size={14} aria-hidden="true" />
                  {$ui("Open to the side")}
                </button>
                <button
                  type="button"
                  class="primary-button"
                  aria-describedby="{id}-latest"
                  onclick={(event) => open(latest, event)}
                  onauxclick={(event) => open(latest, event)}>
                  {latest.openLabel}
                  <ArrowRight size={14} aria-hidden="true" />
                </button>
              </div>
            {:else}
              <div class="entry-actions">
                <span>{$ui("Workspace unavailable")}</span>
                <button type="button" class="quiet-button" onclick={onExtensions}
                  >{$messages.workspace.openExtensions}</button>
              </div>
            {/if}
          </div>
        </section>
      {:else if section.kind === "note" && section.text.trim()}
        <section class="widget" aria-labelledby="{id}-{section.id}">
          {@render sectionHeading(section)}
          <p class="note">{section.text}</p>
        </section>
      {:else if section.kind === "templates" || section.kind === "buttons"}
        {@const rows = section.items.flatMap((item) => {
          const target = resolve(item);
          return target ? [{ item, target }] : [];
        })}
        {#if rows.length && section.kind === "buttons"}
          <section class="widget" aria-labelledby="{id}-{section.id}">
            {@render sectionHeading(section)}
            <div class="buttons" inert={!!draft}>
              {#each rows as { item, target }}
                <button
                  class="quiet-button"
                  type="button"
                  title={target.label}
                  onclick={(event) => activate(item, event)}
                  onauxclick={(event) => activate(item, event)}>
                  {@render itemGlyph(item, target)}
                  {item.label?.trim() || target.label}
                </button>
              {/each}
            </div>
          </section>
        {:else if rows.length}
          <section class="start" aria-labelledby="{id}-{section.id}">
            {@render sectionHeading(section)}
            {#if section.id === "start" && !empty && creation.canLinkPerson}
              <p>{$ui("Link a character to your draft by typing @ and their name.")}</p>
            {/if}
            <div class="rows" inert={!!draft}>
              {#each rows as { item, target }}
                <button type="button" class="row shortcut" onclick={(event) => activate(item, event)}>
                  {@render itemGlyph(item, target)}
                  <strong>{item.label?.trim() || target.label}</strong>
                  <span
                    >{item.label?.trim() ? target.label + " · " : ""}{item.kind === "gallery" && rows.length > 1
                      ? $ui("Browse the other entry types in this project.")
                      : target.description}</span>
                  <ChevronRight size={14} aria-hidden="true" />
                </button>
              {/each}
            </div>
          </section>
        {/if}
      {:else if section.kind === "recent" && activity.edits.length}
        <section class="edits" aria-labelledby="{id}-recent">
          {@render sectionHeading(section)}
          <div class="rows" inert={!!draft}>
            {#each activity.edits as recent (recent.entity.id)}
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
                  <span class="recovery" title={$ui("Workspace unavailable")}
                    >{$messages.workspace.openExtensions}</span>
                {/if}
                <ChevronRight size={14} aria-hidden="true" />
              </button>
            {/each}
          </div>
        </section>
      {/if}
    {/each}

    {#if !creation.hasTemplates}
      <section class="start" inert={!!draft}>
        <h2>{workspaces.length ? $ui("No templates available") : $messages.workspace.noWorkspaces}</h2>
        <p>
          {workspaces.length
            ? $ui("Enable a module with a creation template to get started.")
            : $messages.workspace.enableWorkspace}
        </p>
        <button type="button" class="quiet-button" onclick={onExtensions}>{$messages.workspace.openExtensions}</button>
      </section>
    {/if}

    {#if activeEntityCount || workspaces.length || snapshotChangeCount}
      <footer inert={!!draft}>
        <div class="counts" role="group" aria-label={$messages.workspace.projectSummary}>
          {#if activeEntityCount}
            <span
              >{activeEntityCount === 1
                ? $ui("{0} active entry", activeEntityCount)
                : $ui("{0} active entries", activeEntityCount)}</span>
          {/if}
          {#if workspaces.length}
            <span
              >{workspaces.length === 1
                ? $ui("{0} workspace", workspaces.length)
                : $ui("{0} workspaces", workspaces.length)}</span>
          {/if}
          {#if snapshotChangeCount}
            <span
              >{snapshotChangeCount === 1
                ? $ui("{0} snapshot-ready change", snapshotChangeCount)
                : $ui("{0} snapshot-ready changes", snapshotChangeCount)}</span>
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
            {#if browsing}<ChevronDown size={14} aria-hidden="true" />{:else}<ChevronRight
                size={14}
                aria-hidden="true" />{/if}
          </button>
        {/if}
      </footer>
    {/if}
    {#if workspaces.length}
      <div class="rows" id="{id}-workspaces" bind:this={directory} hidden={!browsing || !!draft}>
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
{/snippet}

{#if draft}
  <dialog
    class="customization"
    aria-label={$ui("Customize Home")}
    {@attach showDialog}
    oncancel={(event) => {
      event.preventDefault();
      editor?.back();
    }}>
    <div class="preview">{@render page()}</div>
    <HomeEditor
      {search}
      {choices}
      bind:this={editor}
      bind:draft
      {projectName}
      {creation}
      {heading}
      {resolve}
      glyph={itemGlyph}
      {failure}
      {save}
      {cancel}
      {requestClose} />
  </dialog>
{:else}
  {@render page()}
{/if}

<style>
.customization {
  position: fixed;
  inset: var(--shell-topbar-height, 44px) auto 0;
  margin: 0;
  padding: 0;
  border: 0;
  max-width: 100%;
  max-height: none;
  height: calc(100vh - var(--shell-topbar-height, 44px));
  background: var(--canvas);
  color: var(--ink);
  overflow: hidden;
}
.customization[open] {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 372px;
}
.customization::backdrop {
  background: transparent;
}
.preview {
  overflow: auto;
  container: workbench / inline-size;
}
.preview-label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.project-actions {
  flex-wrap: wrap;
}
.project-actions .customize {
  color: var(--link-ink);
  font-weight: 600;
}
h2 {
  display: flex;
  gap: 10px;
  align-items: center;
}
h2 :global(svg) {
  flex: none;
}
h2 .text-action {
  margin-left: auto;
  justify-content: center;
  width: var(--control-min-height);
}
@container workbench (max-width: 960px) {
  .customization[open] {
    grid-template-columns: 100%;
    grid-template-rows: minmax(0, 1fr) minmax(0, 36%);
  }
  .preview {
    grid-row: 2;
    border-top: 1px solid var(--line-strong);
  }
}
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
header,
.project-actions,
.notice,
.featured,
.identity,
.metadata,
.entry-actions,
footer,
.counts,
.text-action {
  display: flex;
  align-items: center;
  gap: 8px 12px;
}
header,
.notice,
.featured,
footer {
  justify-content: space-between;
  gap: 12px 24px;
}
header,
.notice,
.metadata,
.entry-actions,
footer,
.counts {
  flex-wrap: wrap;
}
header {
  padding-bottom: 22px;
  border-bottom: 1px solid var(--line);
}
h1,
h2,
p {
  margin: 0;
}
h1 {
  font: var(--type-project);
  letter-spacing: -0.035em;
}
h2 {
  font: var(--type-section);
  font-size: 1.5rem;
  letter-spacing: -0.025em;
}
.project-actions,
.metadata,
.entry-actions,
p,
footer,
.row {
  color: var(--secondary-ink);
}
.text-action,
.row {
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
.project-actions button {
  color: inherit;
  font-weight: 400;
}
.metadata,
.counts,
.row span {
  font-weight: 400;
}
.metadata,
.date {
  font-variant-numeric: tabular-nums;
}
.text-action:hover {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.notice {
  margin-top: 16px;
  padding: 10px 14px;
  border: 1px solid var(--warning-line);
  border-radius: var(--control-radius);
  background: var(--warning-bg);
  color: var(--warning);
}
.notice span {
  flex: 1 1 320px;
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  margin-top: 10px;
}
.buttons button {
  max-width: 100%;
}
.buttons :global(svg) {
  flex: none;
  color: var(--link-ink);
}
.note {
  margin-top: 10px;
  border-inline-start: 2px solid var(--line-strong);
  padding: 4px 16px;
  white-space: pre-wrap;
  color: var(--ink);
  font: var(--type-article);
  font-size: 1.125rem;
  line-height: 1.5;
  max-width: 76ch;
}
.continue,
.start,
.edits,
.widget {
  margin-top: var(--section-gap);
}
.continue {
  padding-bottom: 16px;
  border-bottom: 1px solid var(--line);
}
.featured {
  margin-top: 12px;
}
.identity {
  min-width: 0;
  gap: 16px;
}
.identity strong {
  font: var(--type-row);
  font-size: 1.0625rem;
  font-weight: 650;
}
.metadata {
  margin-top: 2px;
  gap: 2px 10px;
}
.entry-actions {
  min-width: 0;
  justify-content: flex-end;
  column-gap: 20px;
}
.entry-actions > button {
  max-width: 100%;
}
.entry-actions :global(svg) {
  flex: none;
}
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
.row:hover,
.row:focus-visible {
  background: var(--selection-bg);
}
.row:focus-visible {
  outline-offset: -2px;
}
.project-home :global(.entity-glyph) {
  background: transparent;
}
.edits h2 {
  font: var(--type-section);
}
.recent {
  grid-template-columns: 16px minmax(0, 1fr) minmax(0, 20%) minmax(0, max(12%, 7.5rem)) 14px;
  min-height: var(--row-min-height);
}
.date,
.count,
.recovery {
  text-align: end;
}
.recovery {
  color: var(--link-ink);
}
footer {
  margin-top: 16px;
}
.counts {
  gap: 4px 10px;
}
.counts span + span::before {
  content: "·";
  margin-inline-end: 10px;
}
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
  header {
    padding-bottom: 15px;
  }
  .continue {
    padding-bottom: 12px;
  }
  .featured {
    margin-top: 8px;
  }
  footer {
    margin-top: 10px;
  }
}
.project-home.empty {
  --shortcut-height: 63px;
  padding-top: 54px;
}
.empty header {
  padding-bottom: 25px;
}
.empty .start {
  margin-top: 58px;
}
.empty h2 {
  font: var(--type-subject);
}
.empty .start .rows {
  margin-top: 36px;
}
.empty footer {
  margin-top: 72px;
}
@container workbench (max-width: 780px) {
  .project-home,
  .project-home.empty {
    width: calc(100% - 40px);
    padding-top: 24px;
  }
  .featured {
    flex-direction: column;
    align-items: start;
  }
  .entry-actions {
    justify-content: flex-start;
  }
  .recent {
    grid-template-columns: 16px minmax(0, 1fr) minmax(0, 22%) minmax(0, 22%) 14px;
  }
  .empty .start,
  .empty footer {
    margin-top: 32px;
  }
  .empty .start .rows {
    margin-top: 24px;
  }
}
@container workbench (max-width: 620px) {
  .row {
    grid-template-columns: 18px minmax(0, 1fr) auto 14px;
    padding-block: 10px;
  }
  .row strong {
    grid-column: 2 / 4;
  }
  .row > span {
    grid-row: 2;
    grid-column: 2;
  }
  .row > .date,
  .row > .count,
  .row > .recovery {
    grid-column: 3;
  }
  .row > :global(svg:last-child) {
    grid-column: 4;
    grid-row: 1 / 3;
  }
  .shortcut > span {
    grid-column: 2 / 4;
  }
}
</style>
