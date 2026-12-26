<script lang="ts">
import { List, ListTree } from "@lucide/svelte";
import { messages } from "$lib/i18n";
import type { Snippet } from "svelte";
import type { CollectionViewMode } from "$lib/modules/workspace";

interface Props {
  kicker?: string;
  count: number;
  label: string;
  singularLabel: string;
  viewMode: CollectionViewMode;
  groupedAriaLabel?: string;
  controls: Snippet;
  children: Snippet;
  footer?: Snippet;
  hidden?: boolean;
  allowOverflow?: boolean;
  element?: HTMLElement | null;
  listElement?: HTMLDivElement | null;
  onViewModeChange: (mode: CollectionViewMode) => void;
  onScroll: () => void;
}

let {
  kicker,
  count,
  label,
  singularLabel,
  viewMode,
  groupedAriaLabel,
  controls,
  children,
  footer,
  hidden = false,
  allowOverflow = false,
  element = $bindable(null),
  listElement = $bindable(null),
  onViewModeChange,
  onScroll,
}: Props = $props();
</script>

<aside
  bind:this={element}
  class:hidden
  class:count-only={!kicker}
  class:allow-overflow={allowOverflow}
  class="collection-panel panel-surface"
  aria-label={$messages.workspace.collection(label)}>
  <div class="panel-heading">
    <div>
      {#if kicker}<span class="panel-kicker">{kicker}</span>{/if}
      <strong>{$messages.workspace.count(count, singularLabel, label)}</strong>
    </div>
    <div class="view-mode-toggle">
      <button
        type="button"
        aria-pressed={viewMode === "flat"}
        aria-label={$messages.workspace.flatList}
        onclick={() => onViewModeChange("flat")}><List size={16} aria-hidden="true" /></button
      ><button
        type="button"
        aria-pressed={viewMode === "grouped"}
        aria-label={groupedAriaLabel ?? $messages.workspace.groupedByType}
        onclick={() => onViewModeChange("grouped")}><ListTree size={16} aria-hidden="true" /></button>
    </div>
  </div>

  {@render controls()}
  <div class="collection-list" class:allow-overflow={allowOverflow} bind:this={listElement} onscroll={onScroll}>
    {@render children()}
  </div>
  {#if footer}{@render footer()}{/if}
</aside>

<style>
.collection-panel {
  display: flex;
  min-width: 0;
  min-height: 650px;
  flex-direction: column;
  overflow: clip;
  border: 1px solid var(--line);
  border-radius: var(--pane-radius, 12px);
  background: var(--surface);
  box-shadow: var(--pane-shadow, var(--shadow-sm));
}
/* Empty-state create menus extend past the pane; don't clip them. */
.collection-panel.allow-overflow,
.collection-panel:has(:global(.entity-empty)) {
  overflow: visible;
}
.hidden {
  display: none;
}
.panel-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 18px 17px 12px;
}
.panel-heading > div {
  min-width: 0;
}
.panel-heading strong {
  display: block;
  margin-top: 5px;
  font: 500 28px var(--font-display);
}
.count-only .panel-heading {
  padding: 12px 12px 8px 16px;
  flex-wrap: wrap;
  gap: 4px;
}
.count-only .panel-heading strong {
  margin: 0;
  font: var(--type-row);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}
.count-only .collection-list {
  grid-template-columns: minmax(0, 1fr);
  gap: 2px;
  padding-inline: 8px;
}
.view-mode-toggle {
  display: flex;
  margin-inline-start: auto;
  padding: 2px;
  border-radius: var(--control-radius);
  background: var(--canvas);
}
.view-mode-toggle button {
  display: grid;
  width: var(--control-min-height);
  min-height: var(--control-min-height);
  padding: 0;
  place-items: center;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
}
.view-mode-toggle button:hover,
.view-mode-toggle button[aria-pressed="true"] {
  background: var(--surface);
  color: var(--link-ink);
}
.view-mode-toggle button[aria-pressed="true"] {
  border-color: var(--control-border);
}
.collection-list {
  display: grid;
  min-height: 0;
  flex: 1;
  align-content: start;
  gap: 8px;
  overflow-y: auto;
  padding: 4px 12px 14px;
}
.collection-list.allow-overflow,
.collection-list:has(:global(.entity-empty)) {
  overflow: visible;
}
@container workbench (max-width: 760px) {
  .collection-panel {
    width: 100%;
    min-height: auto;
    border-radius: var(--pane-radius, 11px);
  }
  .collection-list {
    -webkit-overflow-scrolling: touch;
  }
  .panel-heading strong {
    font-size: 24px;
  }
}
</style>
