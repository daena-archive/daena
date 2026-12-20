<script lang="ts">
import { Crosshair, Hexagon, MapPin, Route } from "@lucide/svelte";
import { featureName, type VectorFeature } from "./types";

let {
  visible,
  shapes,
  selected,
  onselect,
  onfit,
}: {
  visible: boolean;
  shapes: VectorFeature[];
  selected: Set<string>;
  onselect: (id: string, extend: boolean) => void;
  onfit: (id: string) => void;
} = $props();

const pageSize = 25;
let expanded = $state(false);
let offset = $state(0);
const start = $derived(Math.min(offset, Math.floor(Math.max(0, shapes.length - 1) / pageSize) * pageSize));
const end = $derived(Math.min(start + pageSize, shapes.length));
</script>

{#if shapes.length}
  <details bind:open={expanded}>
    <summary>Shapes ({shapes.length})</summary>
    {#if expanded}
      {#each shapes.slice(start, end) as shape, i (shape.id)}
        {@const type = shape.geometry.type}
        {@const Icon = type.includes("Point") ? MapPin : type.includes("Line") ? Route : Hexagon}
        {@const name = featureName(shape) || `${type} ${start + i + 1}`}
        <div class:chosen={selected.has(shape.id)}>
          <button
            type="button"
            disabled={!visible}
            aria-pressed={selected.has(shape.id)}
            title={visible ? name : "Show this layer to select shapes"}
            onclick={(event) => onselect(shape.id, event.shiftKey)}>
            <Icon size={13} aria-hidden="true" /><span>{name}</span>
          </button>
          <button
            type="button"
            disabled={!visible}
            aria-label={`Fit ${name}`}
            title="Fit shape"
            onclick={() => onfit(shape.id)}><Crosshair size={13} aria-hidden="true" /></button>
        </div>
      {/each}
      {#if shapes.length > pageSize}
        <div class="pages">
          <button type="button" disabled={!start} onclick={() => (offset = start - pageSize)}>Previous</button>
          {start + 1}–{end}
          <button type="button" disabled={end === shapes.length} onclick={() => (offset = end)}>Next</button>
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
button:first-child {
  flex: 1;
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
