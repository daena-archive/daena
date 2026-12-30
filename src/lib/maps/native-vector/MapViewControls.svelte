<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Maximize, Minus, Plus } from "@lucide/svelte";

let {
  zoom,
  min = 0,
  max = 8,
  onzoom,
  onfit,
  onpan,
}: {
  zoom: number;
  min?: number;
  max?: number;
  onzoom: (zoom: number) => void;
  onfit?: () => void;
  onpan?: (longitudeDegrees: number, latitudeDegrees: number) => void;
} = $props();

const ZOOM_STEP = 1;
const iconProps = { size: 14, strokeWidth: 1.8, "aria-hidden": true } as const;

function zoomIn() {
  onzoom(Math.min(max, zoom + ZOOM_STEP));
}

function zoomOut() {
  onzoom(Math.max(min, zoom - ZOOM_STEP));
}
</script>

<div class="map-view-controls" aria-label={$ui("Map view")}>
  {#if onpan}
    <div class="pan-pad" role="group" aria-label={$ui("Pan map")}>
      <button
        type="button"
        class="north"
        aria-label={$ui("Pan north")}
        title={$ui("Pan north")}
        onclick={() => onpan(0, 15)}><ChevronUp {...iconProps} /></button>
      <button
        type="button"
        class="west"
        aria-label={$ui("Pan west")}
        title={$ui("Pan west")}
        onclick={() => onpan(-30, 0)}><ChevronLeft {...iconProps} /></button>
      <button
        type="button"
        class="east"
        aria-label={$ui("Pan east")}
        title={$ui("Pan east")}
        onclick={() => onpan(30, 0)}><ChevronRight {...iconProps} /></button>
      <button
        type="button"
        class="south"
        aria-label={$ui("Pan south")}
        title={$ui("Pan south")}
        onclick={() => onpan(0, -15)}><ChevronDown {...iconProps} /></button>
    </div>
  {/if}
  <div class="zoom-stack" role="group" aria-label={$ui("Zoom")}>
    <button type="button" aria-label={$ui("Zoom in")} title={$ui("Zoom in")} disabled={zoom >= max} onclick={zoomIn}
      ><Plus {...iconProps} /></button>
    <button type="button" aria-label={$ui("Zoom out")} title={$ui("Zoom out")} disabled={zoom <= min} onclick={zoomOut}
      ><Minus {...iconProps} /></button>
    {#if onfit}
      <button type="button" aria-label={$ui("Fit world")} title={$ui("Fit world (Home)")} onclick={onfit}
        ><Maximize {...iconProps} /></button>
    {/if}
  </div>
</div>

<style>
.map-view-controls {
  position: absolute;
  z-index: 2;
  right: 10px;
  bottom: 10px;
  display: flex;
  flex-direction: row;
  align-items: flex-end;
  gap: 8px;
  color: #d8e3d9;
  font-size: 12px;
}
.pan-pad {
  display: grid;
  grid-template-columns: 1.45rem 1.45rem 1.45rem;
  grid-template-rows: 1.45rem 1.45rem 1.45rem;
  gap: 1px;
  padding: 3px;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 8px;
  background: rgb(27 40 34 / 92%);
}
.pan-pad button {
  display: grid;
  place-items: center;
  padding: 0;
  line-height: 1;
}
.north {
  grid-column: 2;
  grid-row: 1;
}
.west {
  grid-column: 1;
  grid-row: 2;
}
.east {
  grid-column: 3;
  grid-row: 2;
}
.south {
  grid-column: 2;
  grid-row: 3;
}
.zoom-stack {
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 8px;
  background: rgb(27 40 34 / 92%);
}
.zoom-stack button {
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  padding: 0;
  border-radius: 0;
  line-height: 1;
}
.zoom-stack button + button {
  border-top: 1px solid var(--theme-neutral-border-strong, #405047);
}
button {
  border: 0;
  border-radius: 6px;
  padding: 4px 8px;
  background: transparent;
  color: #edf2ec;
  font: 700 12px system-ui;
  cursor: pointer;
}
button:hover:not(:disabled) {
  background: rgb(255 255 255 / 10%);
}
button:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
button:focus-visible {
  outline: 2px solid var(--theme-warning-border, #f3d39a);
  outline-offset: 2px;
}
</style>
