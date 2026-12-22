<script lang="ts">
import { onMount } from "svelte";
import { ui } from "$lib/i18n/ui";
import SnapshotZoom from "./SnapshotZoom.svelte";
import type { GitSnapshot } from "$lib/project/client";
import { loadSnapshotMap, paint, type ReadMapAsset } from "./snapshot-map";

let {
  result,
  id,
  read,
  compact = false,
}: {
  result: GitSnapshot;
  id: string;
  read: ReadMapAsset;
  compact?: boolean;
} = $props();

let preview = $state.raw<Awaited<ReturnType<typeof loadSnapshotMap>>>();
let zoom = $state(1);
let toggled = $state<string[]>([]);
let failedImage = $state(false);

onMount(() => {
  const job = new AbortController();
  void loadSnapshotMap(result, id, read, job.signal, compact)
    .catch(() => null)
    .then((value) => {
      if (!job.signal.aborted) preview = value;
    });
  return () => job.abort();
});
</script>

{#if preview === undefined}
  <span role="status">{$ui("Loading map…")}</span>
{:else if preview}
  {#if !compact}
    <div class="toolbar">
      <SnapshotZoom bind:zoom fit={$ui("Fit map")} />
      {#each preview.layers as layer}
        <label
          ><input
            class="choice-input"
            type="checkbox"
            checked={layer.defaultVisible !== toggled.includes(layer.id)}
            onchange={() =>
              (toggled = toggled.includes(layer.id)
                ? toggled.filter((id) => id !== layer.id)
                : [...toggled, layer.id])} />{layer.name}</label>
      {/each}
    </div>
  {/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need arrow-key scrolling at higher zoom.) -->
  <div
    class="viewport"
    class:compact
    role={compact ? undefined : "region"}
    aria-label={compact ? undefined : $ui("Scrollable historical map")}
    tabindex={compact ? undefined : 0}>
    <svg
      role="img"
      aria-label={$ui("Historical map preview")}
      viewBox={"0 0 " + preview.width + " " + preview.height}
      style:max-width={compact ? undefined : (44 * zoom * preview.width) / preview.height + "vh"}
      style:width={zoom * 100 + "%"}>
      {#each preview.backgrounds as b}
        <image
          href={b.url}
          x={b.x}
          y={b.y}
          width={b.width}
          height={b.height}
          opacity={b.opacity}
          onerror={() => (failedImage = true)}
          preserveAspectRatio="none" />
      {/each}
      {#each preview.layers as layer}
        {#if layer.defaultVisible !== toggled.includes(layer.id)}
          <g opacity={layer.opacity} style:mix-blend-mode={layer.blendMode}>
            {#if layer.image}<image
                href={layer.image}
                width={preview.width}
                height={preview.height}
                onerror={() => (failedImage = true)}
                preserveAspectRatio="none" />{/if}
            {#each layer.shapes as feature}
              {@const style = feature.style}
              {@const label = feature.label}
              <g
                stroke={paint(style.stroke, "#5e4893")}
                stroke-opacity={style.strokeOpacity}
                stroke-width={style.strokeWidth}
                stroke-dasharray={style.strokeDash?.join(" ")}
                fill={paint(style.fill, "#8f6fd1")}
                fill-opacity={style.fillOpacity}>
                <title>{feature.name || layer.name}</title>
                {#if feature.points}
                  {#each feature.points as point}
                    {#if feature.marker}
                      <path
                        d={feature.marker}
                        vector-effect="non-scaling-stroke"
                        transform={"translate(" +
                          point.join(" ") +
                          ") scale(" +
                          (style.iconSize ?? 20) / (2 * zoom) +
                          ")"} />
                    {:else}
                      <circle
                        cx={point[0]}
                        cy={point[1]}
                        r={style.pointRadius / zoom}
                        vector-effect="non-scaling-stroke" />
                    {/if}
                  {/each}
                {:else}
                  <path
                    d={feature.path}
                    vector-effect="non-scaling-stroke"
                    fill-rule="evenodd"
                    fill={feature.filled ? "inherit" : "none"} />
                {/if}
              </g>
              {#if !compact && label && feature.text && feature.anchor && (label.minZoom == null || zoom >= label.minZoom) && (label.maxZoom == null || zoom <= label.maxZoom)}
                <text
                  transform={"translate(" +
                    feature.anchor.join(" ") +
                    ") scale(" +
                    1 / zoom +
                    ") rotate(" +
                    label.rotation +
                    ")"}
                  x={label.offset[0]}
                  y={label.offset[1]}
                  font-size={label.size}
                  text-anchor="middle"
                  fill={paint(label.color, "#fff")}
                  paint-order="stroke"
                  stroke={paint(label.haloColor, "#222")}
                  stroke-width={label.haloWidth}>{feature.text}</text>
              {/if}
            {/each}
          </g>
        {/if}
      {/each}
    </svg>
  </div>
  {#if compact}
    {#if preview.warnings.length || failedImage || preview.limited}<small>{$ui("Partial preview")}</small>{/if}
  {:else}
    {#if preview.physical}<small>{$ui("Saved terrain and drawings · Relief view")}</small>{/if}
    {#each preview.warnings as warning}<p role="status">{$ui(warning)}</p>{/each}
    {#if failedImage}<p role="status">{$ui("A saved image could not be displayed.")}</p>{/if}
  {/if}
{:else}
  <span
    >{compact
      ? $ui("Preview unavailable")
      : $ui("This map cannot be previewed. Its stored data and attachments are still available below.")}</span>
{/if}

<style>
.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
  margin-bottom: 8px;
}
.toolbar label {
  display: inline-flex;
  gap: 6px;
  align-items: center;
  box-sizing: border-box;
  min-height: var(--control-min-height, 34px);
  padding: 6px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
}
.toolbar label:hover {
  background: var(--surface-warm);
  border-color: var(--line-strong);
}
.toolbar label:has(:focus-visible) {
  outline: 3px solid var(--focus-ring, var(--accent-dark));
  outline-offset: 2px;
}
.viewport {
  overflow: auto;
  max-height: 46vh;
  border: 1px solid var(--line);
  background: var(--canvas);
  border-radius: 8px;
}
svg {
  display: block;
  margin-inline: auto;
  max-width: none;
  isolation: isolate;
}
.compact,
.compact svg {
  height: 100%;
  max-height: none;
  border: none;
  overflow: hidden;
}
.compact + small {
  position: absolute;
  bottom: 0;
  left: 0;
  background: var(--surface);
}
small {
  color: var(--ink-soft);
}
</style>
