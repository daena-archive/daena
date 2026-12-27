<script lang="ts">
import { ui } from "$lib/i18n/ui";
import {
  Circle,
  Settings2,
  Hand,
  Hexagon,
  Magnet,
  Mountain,
  MousePointer2,
  Pencil,
  Redo2,
  Ruler,
  Slash,
  Spline,
  Square,
  SquareStack,
  Undo2,
} from "@lucide/svelte";
import type { VectorDrawMode } from "./types";

let {
  tool,
  canDraw,
  physicalMap,
  mapId = null,
  snapEnabled,
  snapConfigOpen,
  canUndo,
  canRedo,
  editorReady,
  sketching = false,
  onset,
  ontogglesnap,
  ontogglesnapconfig,
  onundo,
  onredo,
}: {
  tool: VectorDrawMode;
  canDraw: boolean;
  physicalMap: boolean;
  mapId?: string | null;
  snapEnabled: boolean;
  snapConfigOpen: boolean;
  canUndo: boolean;
  canRedo: boolean;
  editorReady: boolean;
  sketching?: boolean;
  onset: (tool: VectorDrawMode) => void;
  ontogglesnap: () => void;
  ontogglesnapconfig: (trigger: HTMLButtonElement) => void;
  onundo: () => void;
  onredo: () => void;
} = $props();

const iconProps = { size: 16, strokeWidth: 1.8, "aria-hidden": true } as const;
</script>

<nav class="map-tool-rail" aria-label={$ui("Editing tools")} inert={sketching}>
  <div class="tool-group" role="group" aria-label={$ui("Navigate")}>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "static"}
      aria-pressed={tool === "static"}
      aria-label={$ui("Hand")}
      title={$ui("Hand (H), hold Space to pan")}
      onclick={() => onset("static")}><Hand {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "select"}
      aria-pressed={tool === "select"}
      aria-label={$ui("Select")}
      title={$ui("Select (V)")}
      onclick={() => onset("select")}><MousePointer2 {...iconProps} /></button>
  </div>
  <div class="tool-group" role="group" aria-label={$ui("Draw")}>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "point"}
      aria-pressed={tool === "point"}
      aria-label={$ui("Point")}
      title={$ui("Point (P)")}
      disabled={!canDraw}
      onclick={() => onset("point")}><Circle {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "linestring"}
      aria-pressed={tool === "linestring"}
      aria-label={$ui("Line")}
      title={$ui("Line (L)")}
      disabled={!canDraw}
      onclick={() => onset("linestring")}><Slash {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "polygon"}
      aria-pressed={tool === "polygon"}
      aria-label={physicalMap ? $ui("Polygon") : $ui("Region")}
      title={physicalMap ? $ui("Polygon (G)") : $ui("Region (G) · Draw a polygon")}
      disabled={!canDraw}
      onclick={() => onset("polygon")}><Hexagon {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "rectangle"}
      aria-pressed={tool === "rectangle"}
      aria-label={$ui("Rectangle")}
      title={$ui("Rectangle (R)")}
      disabled={!canDraw}
      onclick={() => onset("rectangle")}><Square {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "freehand"}
      aria-pressed={tool === "freehand"}
      aria-label={$ui("Freehand")}
      title={$ui("Freehand (F)")}
      disabled={!canDraw}
      onclick={() => onset("freehand")}><Pencil {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "trace"}
      aria-pressed={tool === "trace"}
      aria-label={$ui("Trace")}
      title={$ui("Trace (T)")}
      disabled={!canDraw}
      onclick={() => onset("trace")}><Spline {...iconProps} /></button>
    {#if physicalMap}
      <button
        type="button"
        class="icon-button"
        class:active={tool === "landmass"}
        aria-pressed={tool === "landmass"}
        aria-label={$ui("Landmass")}
        title={$ui("Select landmass. Shift adds, Alt subtracts.")}
        disabled={!mapId}
        onclick={() => onset("landmass")}><Mountain {...iconProps} /></button>
    {/if}
  </div>
  <div class="tool-group" role="group" aria-label={$ui("Snap")}>
    <button
      type="button"
      class="icon-button"
      class:active={snapEnabled}
      aria-pressed={snapEnabled}
      aria-label={snapEnabled ? $ui("Snap on") : $ui("Snap off")}
      title={snapEnabled ? $ui("Snap on (\\)") : $ui("Snap off (\\)")}
      disabled={!editorReady}
      onclick={() => ontogglesnap()}><Magnet {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={snapConfigOpen}
      aria-expanded={snapConfigOpen}
      aria-label={$ui("Snap settings")}
      title={$ui("Snap settings")}
      disabled={!editorReady}
      onclick={(event) => ontogglesnapconfig(event.currentTarget)}><Settings2 {...iconProps} /></button>
  </div>
  <div class="tool-group" role="group" aria-label={$ui("Measure")}>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "measure-distance"}
      aria-pressed={tool === "measure-distance"}
      aria-label={$ui("Measure distance")}
      title={$ui("Measure distance (D)")}
      disabled={!editorReady}
      onclick={() => onset("measure-distance")}><Ruler {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "measure-length"}
      aria-pressed={tool === "measure-length"}
      aria-label={$ui("Measure length")}
      title={$ui("Measure length (Shift+M)")}
      disabled={!editorReady}
      onclick={() => onset("measure-length")}><Slash {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      class:active={tool === "measure-area"}
      aria-pressed={tool === "measure-area"}
      aria-label={$ui("Measure area")}
      title={$ui("Measure area (Shift+A)")}
      disabled={!editorReady}
      onclick={() => onset("measure-area")}><SquareStack {...iconProps} /></button>
  </div>
  <div class="tool-group history" role="group" aria-label={$ui("History")}>
    <button
      type="button"
      class="icon-button"
      aria-label={$ui("Undo")}
      title={$ui("Undo (⌘Z)")}
      disabled={!canUndo}
      onclick={() => onundo()}><Undo2 {...iconProps} /></button>
    <button
      type="button"
      class="icon-button"
      aria-label={$ui("Redo")}
      title={$ui("Redo (⇧⌘Z)")}
      disabled={!canRedo}
      onclick={() => onredo()}><Redo2 {...iconProps} /></button>
  </div>
</nav>

<style>
.map-tool-rail {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  width: 44px;
  min-height: 0;
  padding: 8px 5px;
  overflow: auto;
  border-right: 1px solid var(--line, #e4e1d8);
  background: var(--surface, #fffefa);
}
.tool-group {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  padding-bottom: 8px;
  border-bottom: 1px solid var(--line, #e4e1d8);
}
.tool-group.history {
  margin-top: auto;
  padding-bottom: 0;
  border-bottom: 0;
}
.icon-button {
  display: grid;
  width: 34px;
  height: 34px;
  min-width: 34px;
  place-items: center;
  margin: 0 auto;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-soft, #6c6b62);
  cursor: pointer;
}
.icon-button:hover:not(:disabled),
.icon-button:focus-visible {
  border-color: var(--line, #e4e1d8);
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink);
  outline: 0;
}
.icon-button.active,
.icon-button[aria-pressed="true"] {
  border-color: var(--line-strong, #d9cdbd);
  background: var(--theme-success-bg, #e4ece4);
  color: var(--theme-success-text, #2f4e35);
}
.icon-button:disabled {
  opacity: 0.38;
  cursor: not-allowed;
}
@container map-editor (max-width: 900px) {
  .map-tool-rail {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: center;
    width: 100%;
    height: auto;
    padding: 6px 8px;
    border-right: 0;
    border-bottom: 1px solid var(--line, #e4e1d8);
  }
  .tool-group {
    flex-direction: row;
    width: auto;
    padding: 0 8px 0 0;
    border-bottom: 0;
    border-right: 1px solid var(--line, #e4e1d8);
  }
  .tool-group.history {
    margin-top: 0;
    margin-left: auto;
    padding-right: 0;
    border-right: 0;
  }
}
</style>
