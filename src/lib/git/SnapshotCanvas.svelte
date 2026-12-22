<script lang="ts">
import type { GitSnapshot } from "$lib/project/client";
import { ui } from "$lib/i18n/ui";
import { snapshotFrames, type ReadMapAsset } from "./snapshot-map";
import SnapshotMap from "./SnapshotMap.svelte";
import SnapshotZoom from "./SnapshotZoom.svelte";

let {
  result,
  layout,
  read,
  open,
}: {
  result: GitSnapshot;
  layout: unknown;
  read: ReadMapAsset;
  open: (id: string) => void;
} = $props();

let zoom = $state(1);
const frames = $derived(snapshotFrames(layout, result.snapshot.entities));
const bounds = $derived.by(() => {
  if (!frames?.length) return null;
  const left = Math.min(...frames.map((f) => f.x));
  const top = Math.min(...frames.map((f) => f.y));
  const width = Math.max(...frames.map((f) => f.x + f.width)) - left;
  const height = Math.max(...frames.map((f) => f.y + f.height)) - top;
  return { left, top, width, height };
});

// Bound the additional data retained across up to a hundred thumbnails.
// Opening an individual frame has its own per-asset limits.
let remaining = 64 * 1024 * 1024;
let pending = Promise.resolve();
const queued: ReadMapAsset = (mapId, assetId, signal) => {
  const value = pending.then(() => {
    signal.throwIfAborted();
    const file = result.snapshot.assets.find((a) => a.entity_id === mapId && a.id === assetId);
    if (!file || file.size > remaining) throw Error("Open this frame to see the full map.");
    remaining -= file.size;
    return read(mapId, assetId, signal);
  });
  pending = value.then(
    () => {},
    () => {},
  );
  return value;
};
</script>

{#if !frames}
  <p>{$ui("This canvas layout cannot be previewed. Its stored data is available below.")}</p>
{:else if !bounds}
  <p>{$ui("This canvas has no frames.")}</p>
{:else}
  <div class="controls">
    <SnapshotZoom bind:zoom fit={$ui("Fit canvas")} />
    <span>{$ui("Choose a frame to open its saved map.")}</span>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (Allow keyboard scrolling while zoomed.) -->
  <div class="viewport" role="region" aria-label={$ui("Historical canvas")} tabindex="0">
    <div
      class="board"
      style:aspect-ratio={bounds.width / bounds.height}
      style:width={"min(" + zoom * 100 + "%, " + (44 * zoom * bounds.width) / bounds.height + "vh)"}>
      {#each frames as frame (frame.mapId)}
        <button
          class="frame"
          disabled={!frame.name}
          aria-label={frame.name ? $ui("Open {0}", frame.name) : $ui("Missing map")}
          onclick={() => open(frame.mapId)}
          style:left={(100 * (frame.x - bounds.left)) / bounds.width + "%"}
          style:top={(100 * (frame.y - bounds.top)) / bounds.height + "%"}
          style:width={(100 * frame.width) / bounds.width + "%"}
          style:height={(100 * frame.height) / bounds.height + "%"}>
          {#if frame.name}
            <SnapshotMap {result} id={frame.mapId} read={queued} compact />
          {/if}
          <span>{frame.name ?? $ui("Missing map")}</span>
        </button>
      {/each}
    </div>
  </div>
  <div class="controls" aria-label={$ui("Canvas frames")} role="group">
    {#each frames as frame}
      <button class="quiet-button" disabled={!frame.name} onclick={() => open(frame.mapId)}
        >{frame.name ?? $ui("Missing map")}</button>
    {/each}
  </div>
{/if}

<style>
.controls {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  margin: 8px 0;
  color: var(--ink-soft);
  font-size: 13px;
}
.viewport {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
  padding: 14px;
  overflow: auto;
  max-height: calc(44vh + 32px);
}
.board {
  position: relative;
  margin-inline: auto;
}
.frame {
  position: absolute;
  overflow: hidden;
  cursor: pointer;
  padding: 0;
  font: inherit;
  background: var(--surface);
  color: var(--ink);
  border: 1px solid var(--line);
  border-radius: 5px;
}
.frame:disabled {
  cursor: default;
  color: var(--ink-soft);
  border-style: dashed;
}
.frame:enabled:hover,
.frame:focus-visible {
  border-color: var(--accent-dark);
  z-index: 1;
}
.frame span {
  position: absolute;
  top: 0;
  left: 0;
  max-width: 100%;
  padding: 2px 6px;
  background: var(--surface);
  font-size: 12px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
