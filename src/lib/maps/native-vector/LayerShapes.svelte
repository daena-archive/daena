<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { Crosshair, GripVertical, Hexagon, MapPin, Pencil, Route } from "@lucide/svelte";
import { featureName, type VectorFeature } from "./types";

let {
  visible,
  shapes,
  selected,
  onselect,
  onfit,
  onrename,
  ondragshape,
}: {
  visible: boolean;
  shapes: VectorFeature[];
  selected: Set<string>;
  onselect: (id: string, extend: boolean) => void;
  onfit: (id: string) => void;
  onrename?: (id: string, name: string | null) => void;
  ondragshape?: (event: PointerEvent, id: string) => void;
} = $props();

const pageSize = 25;
let expanded = $state(false);
let offset = $state(0);
let renaming = $state<string | null>(null);
function finishRename(id: string, value: string) {
  if (id !== renaming) return;
  renaming = null;
  onrename?.(id, value.trim() || null);
}
function focusName(node: HTMLInputElement) {
  node.focus();
  node.select();
}
const start = $derived(Math.min(offset, Math.floor(Math.max(0, shapes.length - 1) / pageSize) * pageSize));
const end = $derived(Math.min(start + pageSize, shapes.length));
</script>

{#if shapes.length}
  <details bind:open={expanded}>
    <summary>{$ui("Shapes ({0})", shapes.length)}</summary>
    {#if expanded}
      {#each shapes.slice(start, end) as shape, i (shape.id)}
        {@const type = shape.geometry.type}
        {@const Icon = type.includes("Point") ? MapPin : type.includes("Line") ? Route : Hexagon}
        {@const name = featureName(shape) || `${type} ${start + i + 1}`}
        <div class:chosen={selected.has(shape.id)}>
          {#if renaming === shape.id}
            <input
              use:focusName
              aria-label={$ui("Rename {0}", name)}
              maxlength="256"
              value={featureName(shape) ?? ""}
              onblur={(event) => finishRename(shape.id, event.currentTarget.value)}
              onkeydown={(event) => {
                if (event.isComposing) return;
                if (event.key === "Escape") renaming = null;
                if (event.key === "Enter") finishRename(shape.id, event.currentTarget.value);
              }} />
          {:else}
            {#if ondragshape}
              <span
                class="grip"
                aria-hidden="true"
                title={$ui("Drag to another drawing layer or select and use Move to layer")}
                onpointerdown={(event) => ondragshape?.(event, shape.id)}><GripVertical size={13} /></span>
            {/if}
            <button
              class="shape-name"
              type="button"
              disabled={!visible}
              aria-pressed={selected.has(shape.id)}
              title={visible ? name : $ui("Show this layer to select shapes")}
              onclick={(event) => onselect(shape.id, event.shiftKey)}>
              <Icon size={13} aria-hidden="true" /><span>{name}</span>
            </button>
            {#if onrename}
              <button
                type="button"
                aria-label={$ui("Rename {0}", name)}
                title={$ui("Rename shape")}
                onclick={() => (renaming = shape.id)}><Pencil size={12} /></button>
            {/if}
            <button
              type="button"
              disabled={!visible}
              aria-label={$ui("Fit {0}", name)}
              title={$ui("Fit shape")}
              onclick={() => onfit(shape.id)}><Crosshair size={13} aria-hidden="true" /></button>
          {/if}
        </div>
      {/each}
      {#if shapes.length > pageSize}
        <div class="pages">
          <button type="button" disabled={!start} onclick={() => (offset = start - pageSize)}>{$ui("Previous")}</button>
          {start + 1}–{end}
          <button type="button" disabled={end === shapes.length} onclick={() => (offset = end)}>{$ui("Next")}</button>
        </div>
      {/if}
    {/if}
  </details>
{/if}

<style>
details {
  border-top: 1px solid var(--line);
  padding: 4px 8px;
  color: var(--ink-soft);
  font-size: 12px;
}
summary {
  padding: 4px;
  cursor: pointer;
}
div,
button {
  display: flex;
  gap: 6px;
  align-items: center;
}
div {
  border-radius: 5px;
}
button {
  min-width: 0;
  border: 0;
  padding: 6px;
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: pointer;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
.shape-name {
  flex: 1;
}
.grip {
  display: flex;
  padding: 6px 1px;
  cursor: grab;
  touch-action: none;
}
input {
  flex: 1;
  min-width: 0;
  font: inherit;
  padding: 5px;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 5px;
}
button:hover:not(:disabled) {
  color: var(--ink);
  text-decoration: underline;
}
span {
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.chosen {
  color: var(--theme-success-text);
  background: var(--theme-success-bg);
  font-weight: 600;
}
.pages {
  justify-content: space-between;
}
.pages button {
  flex: none;
}
</style>
