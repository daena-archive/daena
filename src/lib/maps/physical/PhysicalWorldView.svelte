<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { tick, untrack } from "svelte";
import {
  ChartColumn,
  Layers,
  List,
  Minus,
  Plus,
  PanelLeftClose,
  PanelLeftOpen,
  Scan,
  X,
  Crosshair,
} from "@lucide/svelte";
import { RENDERER_UNAVAILABLE, createMapAdapter, type MapAdapter } from "../openlayers/MapAdapter";
import type { RuntimeBackground } from "../openlayers/background-registry";
import { PHYSICAL_COORDINATE_SPACE, extentOf } from "../editor/coordinate-space";
import { seaIce } from "./raster";
import MapperStats from "./MapperStats.svelte";
import {
  hasSeasons,
  inspectLocation,
  overlays,
  scales,
  seasons,
  views,
  type Display,
  type Location,
  type Products,
} from "./mapper-preview";

let {
  raster,
  failed,
  products,
  display,
  busy,
  focused,
  reviewing,
  expanded = $bindable(false),
  seed,
  point = $bindable(null),
  ondisplay,
  onPreviewRendered,
  onerror,
}: {
  raster: HTMLCanvasElement | null;
  failed: boolean;
  products: Products | null;
  display: Display;
  busy: boolean;
  focused: boolean;
  reviewing: boolean;
  expanded: boolean;
  seed: number | undefined;
  point: Location | null;
  ondisplay: (next: Display) => boolean;
  onPreviewRendered: (canvas: HTMLCanvasElement) => void;
  onerror: (message: string) => void;
} = $props();
const tools = [
  { name: "Layers", icon: Layers },
  { name: "Legend", icon: List },
  { name: "World stats", icon: ChartColumn },
] as const;
type Tool = (typeof tools)[number]["name"] | "Location";
const layerKeys = Object.keys(overlays) as (keyof typeof overlays)[];
const availableLayers = $derived(
  layerKeys.filter((key) => {
    if (key === "iceVisible") return display.view === "terrain";
    if (key === "lakesVisible") return display.view !== "biome";
    if (key === "windsVisible") return display.view !== "wind";
    return true;
  }),
);
let tool = $state<Tool | null>(null);
let opener: HTMLButtonElement | undefined;
let fittedZoom: number | undefined;
let dismiss = $state<HTMLButtonElement>();
let host = $state<HTMLDivElement | null>(null);
let editor = $state.raw<MapAdapter | null>(null);
const reading = $derived(products && point ? inspectLocation(point, products, display) : null);
const scale = $derived(scales[display.view]);
const seasonal = $derived(hasSeasons(display.view));
const hasIce = $derived(
  products && (products.hydrology.iceCells.some(Boolean) || products.climate.biomeClass.some(seaIce)),
);
const hasInlandWater = $derived(products?.water.inland.some(Boolean));

function clearLocation() {
  point = null;
  if (tool === "Location") tool = null;
}
async function toggleTool(next: Tool, button: HTMLButtonElement) {
  opener = button;
  tool = tool === next ? null : next;
  if (tool) {
    await tick();
    dismiss?.focus({ preventScroll: true });
  }
}
// Native controls change before their event runs. Restore the visible
// choice when a new canvas could not be painted.
function changeView(key: "view" | "season", input: HTMLSelectElement) {
  if (!ondisplay({ ...display, [key]: input.value })) input.value = display[key];
}
function changeLayer(key: keyof typeof overlays, input: HTMLInputElement) {
  if (!ondisplay({ ...display, [key]: input.checked })) input.checked = display[key];
}
function zoom(steps: number) {
  if (editor) editor.setZoom(editor.currentView().zoom + steps);
}

function inspect(next: Location) {
  if (!products || busy || !(Math.abs(next[0]) <= 180 && Math.abs(next[1]) <= 90)) return false;
  point = next;
  return true;
}
function closeTool() {
  tool = null;
  opener?.focus();
}
function fit() {
  editor?.resize();
  editor?.fitExtent();
  fittedZoom = editor?.currentView().zoom;
}

function backgroundFrom(canvas: HTMLCanvasElement | null): RuntimeBackground | null {
  return canvas
    ? {
        id: "physical",
        url: "",
        canvas,
        onPreviewRendered,
        width: canvas.width,
        height: canvas.height,
        extent: extentOf(PHYSICAL_COORDINATE_SPACE),
        visible: true,
        locked: true,
        opacity: 1,
        order: 0,
      }
    : null;
}

$effect(() => {
  const container = host;
  if (!container) return;
  const created = untrack(() =>
    createMapAdapter(container, {
      // The preview is painted from the sampled grids. No authored features
      // or hidden vector geometry need to be indexed for coordinate picks.
      draft: { type: "FeatureCollection", features: [] },
      layers: [],
      activeLayerId: null,
      coordinateSpace: PHYSICAL_COORDINATE_SPACE,
      setActiveLayerId() {},
      onDiagnostic(code, detail) {
        if (code === RENDERER_UNAVAILABLE) onerror(detail);
      },
      onCoordinateClick: inspect,
      get backgrounds() {
        const next = backgroundFrom(raster);
        return next ? [next] : [];
      },
      initialView: { center: [0, 0], zoom: 1, rotation: 0 },

      readOnly: true,
      labelsVisible: false,
    }),
  );
  if ("error" in created) {
    onerror(created.detail);
    return;
  }
  editor = created;
  created.setMode("static");
  return () => {
    created.dispose();
    if (editor === created) editor = null;
  };
});

$effect(() => {
  const next = backgroundFrom(raster);
  editor?.syncBackgrounds(next ? [next] : []);
});

$effect(() => {
  if (seed === undefined || !editor) return;
  untrack(() => {
    clearLocation();
    fit();
  });
});
// Enlarge a fitted world with its viewport. A manually chosen camera always wins.
$effect(() => {
  const container = host;
  if (!container || !editor) return;
  const observer = new ResizeObserver(() => {
    const view = editor?.currentView();
    if (
      view &&
      view.zoom === fittedZoom &&
      view.center[0] === 0 &&
      view.center[1] === 0 &&
      container.clientWidth &&
      container.clientHeight
    )
      fit();
  });
  observer.observe(container);
  return () => observer.disconnect();
});
$effect(() => {
  editor?.markPoint(point);
});
$effect(() => {
  if (!focused || !tool) return;
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    event.preventDefault();
    closeTool();
  };
  window.addEventListener("keydown", escape, true);
  return () => window.removeEventListener("keydown", escape, true);
});
</script>

<div class="preview">
  {#if products}
    <div class="toolbar" role="group" aria-label={$ui("Preview controls")}>
      <div class="map-view">
        {#if !reviewing}
          <button
            type="button"
            aria-label={expanded ? $ui("Show settings") : $ui("Hide settings")}
            title={expanded ? $ui("Show settings") : $ui("Hide settings")}
            onclick={() => (expanded = !expanded)}>
            {#if expanded}<PanelLeftOpen size={17} />{:else}<PanelLeftClose size={17} />{/if}
          </button>
        {/if}
        <label
          ><span>{$ui("View")}</span>
          <select disabled={busy} value={display.view} onchange={(e) => changeView("view", e.currentTarget)}>
            {#each Object.entries(views) as [id, name]}<option value={id}>{$ui(name)}</option>{/each}
          </select>
        </label>
        {#if seasonal}
          <label
            ><span>{$ui("Season")}</span>
            <select disabled={busy} value={display.season} onchange={(e) => changeView("season", e.currentTarget)}>
              {#each Object.entries(seasons) as [id, name]}<option value={id}>{$ui(name)}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      <div class="tools">
        {#each tools as item}
          {@const Icon = item.icon}
          <button
            type="button"
            aria-expanded={tool === item.name}
            title={$ui(item.name)}
            onclick={(e) => toggleTool(item.name, e.currentTarget)}>
            <Icon size={16} /><span>{$ui(item.name)}</span>
          </button>
        {/each}
      </div>
      <div class="zoom">
        <button type="button" aria-label={$ui("Zoom out")} title={$ui("Zoom out")} onclick={() => zoom(-1)}
          ><Minus size={16} /></button>
        <button type="button" aria-label={$ui("Zoom in")} title={$ui("Zoom in")} onclick={() => zoom(1)}
          ><Plus size={16} /></button>
        <button type="button" onclick={fit} title={$ui("Fit world")}><Scan size={16} />{$ui("Fit world")}</button>
      </div>
    </div>
  {/if}
  <div class="frame" class:unloaded={!products}>
    <!-- OpenLayers needs a focusable target for its keyboard pan and zoom interactions. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div
      class="viewport"
      bind:this={host}
      role="application"
      tabindex={products ? 0 : -1}
      aria-label={$ui("Physical world map. Arrow keys pan. Enter inspects the centre.")}
      onkeydown={(e) => {
        if (e.key === "Enter" && editor) inspect(editor.currentView().center);
      }}>
    </div>
    {#if !products && !busy && !failed}
      <div class="empty">{$ui("Generate a preview to explore the terrain and climate.")}</div>
    {/if}
    {#if tool && products}
      <section class="drawer" aria-label={$ui(tool)}>
        <header>
          <h3>{tool === "Legend" ? $ui(views[display.view]) : $ui(tool)}</h3>
          <button type="button" aria-label={$ui("Close panel")} bind:this={dismiss} onclick={closeTool}
            ><X size={16} /></button>
        </header>
        {#if tool === "Layers"}
          {#each availableLayers as key}
            <label
              ><input
                type="checkbox"
                checked={display[key]}
                disabled={busy}
                onchange={(e) => changeLayer(key, e.currentTarget)} />{$ui(overlays[key])}</label>
          {/each}
          {#if display.view === "wind"}<p>{$ui("Wind streamlines follow the selected season.")}</p>{/if}
          {#if !hasInlandWater}<p>{$ui("No inland water is visible at this scale.")}</p>{/if}
          {#if display.view === "terrain" && !hasIce}<p>{$ui("This world has no ice cover.")}</p>{/if}
          {#if !products.hazards.metrics.volcanicSourceCount}<p>{$ui("This world has no volcanic centres.")}</p>{/if}
        {:else if tool === "Location" && reading}
          <strong>{reading.coordinates}</strong>
          <p>{reading.headline}</p>
          {#each reading.details as item}<p class="measurement">{item}</p>{/each}
        {:else if tool === "World stats"}
          <MapperStats climate={products.climate} hydrology={products.hydrology} hazards={products.hazards} />
        {:else}
          {#if seasonal}<p>
              {display.season !== "annual"
                ? $ui("{0} solstice", $ui(seasons[display.season]))
                : $ui(seasons[display.season])}
              {#if display.view === "precipitation"}
                · {display.season === "annual" ? $ui("mm per year") : $ui("mm in the solstice month")}{/if}
            </p>{/if}
          {#if ["temperature", "precipitation", "aridity", "freeze"].includes(display.view)}
            <p>{$ui("Colours show land conditions. Ocean colours show depth.")}</p>
          {/if}
          {#if display.view === "storm" || display.view === "storm-track"}<p>
              {$ui("Relative to this world’s peak. The scale does not give event probabilities.")}
            </p>{/if}
          {#if scale}
            <div class="bar" style:background={"linear-gradient(to right, " + scale[0] + ")"}></div>
            <div class="ends"><span>{$ui(scale[1])}</span><span>{$ui(scale[2])}</span></div>
          {/if}
          {#if display.view === "terrain"}
            <div class="bar sea"></div>
            <div class="ends"><span>{$ui("Shallows")}</span><span>{$ui("4,000+ m deep")}</span></div>
            {#if display.iceVisible && hasIce}<p>
                <i style:background="#e8f2f8"></i>{$ui("Land ice or perennial sea ice")}
              </p>
              <p><i style:background="#94c5dc"></i>{$ui("Seasonal sea ice")}</p>{/if}
          {:else if display.view === "biome"}
            {#each products.climate.biomeLegend as entry}
              <div><i style:background={entry.fill}></i>{$ui(entry.name)}</div>
            {/each}
          {:else if display.view === "freeze"}
            <p><i style:background="#d2e6f5"></i>{$ui("Both solstices below 0 °C")}</p>
            <p><i style:background="#aad2e6"></i>{$ui("One solstice below 0 °C")}</p>
            <p>{$ui("Terrain colours remain where neither solstice freezes. See Terrain for ice cover.")}</p>
          {:else if display.view === "aridity"}
            <p>{$ui("Share of evaporative demand that rainfall leaves unmet.")}</p>
          {:else if display.view === "storm"}
            <p>{$ui("Potential for storm formation over warm seas. Wind shear can suppress formation.")}</p>
          {:else if display.view === "storm-track"}
            <p>
              {$ui(
                "Potential paths of storms carried by prevailing winds. These patterns describe long-term conditions.",
              )}
            </p>
          {/if}
          {#if display.view !== "biome" && display.lakesVisible && hasInlandWater}<p>
              <i style:background="#2a848a"></i>{$ui("Inland water")}
            </p>{/if}
          {#if display.view === "wind" || display.windsVisible}
            <p>
              {display.view === "wind"
                ? $ui("Streamlines taper downwind. Wider strokes show stronger winds, with mid-width at 6 m/s.")
                : $ui("Annual streamlines taper downwind. Wider strokes show stronger winds, with mid-width at 6 m/s.")}
            </p>
            <p>
              <i style:background="#48a8e8"></i>{$ui("Westward")} <i style:background="#e89c30"></i>{$ui("Eastward")}
            </p>
            <p>
              <i style:background="#40c4a8"></i>{$ui("Northward")} <i style:background="#c460a8"></i>{$ui("Southward")}
            </p>
          {/if}
          {#if display.earthquakeHazardVisible || display.volcanicHazardVisible}<p>
              {$ui("Hazard percentages measure relative potential over time.")}
            </p>{/if}
          {#if display.earthquakeHazardVisible}<p>
              <i style:background="#e24e40"></i>{$ui("Earthquake potential · red deepens to 40%")}
            </p>{/if}
          {#if display.volcanicHazardVisible}<p>
              <i style:background="#ec8e30"></i>{$ui("Eruption potential · amber deepens to 40%")}
            </p>{/if}
          {#if display.volcanicSourcesVisible}<p>
              {$ui("▲ Volcanoes · red for vigorous activity, orange for moderate, grey for lower activity.")}
            </p>{/if}
        {/if}
      </section>
    {/if}
  </div>
  {#if products}
    <div class="inspector">
      <Crosshair size={16} />
      <div role="status">
        {#if reading}
          <div class="readout">
            <strong>{reading.coordinates}</strong><br />
            {reading.headline}
          </div>
        {:else}{$ui("Select a location to inspect it, or focus the map and press Enter.")}{/if}
      </div>
      {#if point}
        <button
          type="button"
          aria-expanded={tool === "Location"}
          onclick={(e) => toggleTool("Location", e.currentTarget)}>{$ui("Details")}</button>
        <button type="button" aria-label={$ui("Clear location")} disabled={busy} onclick={clearLocation}
          ><X size={15} /></button
        >{/if}
    </div>
  {/if}
</div>

<style>
.preview {
  container-type: inline-size;
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 0;
  min-width: 0;
  color-scheme: dark;
  font-size: 0.8rem;
  line-height: 1.45;
}
.toolbar,
.map-view,
.tools,
.zoom,
button,
label,
header,
.ends,
.inspector {
  display: flex;
  align-items: center;
  gap: 0.35rem;
}
.toolbar {
  padding: 0.5rem 0.65rem;
  border-bottom: 1px solid var(--line);
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  gap: 0.5rem;
}
.zoom {
  justify-content: flex-end;
}
.map-view,
label,
select {
  min-width: 0;
}
.map-view label span {
  position: absolute;
  clip-path: inset(50%);
  width: 1px;
  height: 1px;
  overflow: hidden;
}
button,
select {
  height: 2rem;
  font: inherit;
  cursor: pointer;
  white-space: nowrap;
  border: 1px solid transparent;
  color: var(--ink);
  background: transparent;
  border-radius: 0.38rem;
  padding: 0 0.45rem;
}
button {
  justify-content: center;
}
select {
  background: var(--surface-muted);
  border-color: var(--control-border);
  color: var(--ink);
  padding-left: 0.55rem;
}
button:hover,
button[aria-expanded="true"] {
  color: var(--link-ink);
  background: var(--selection-bg);
}
button[aria-expanded="true"] {
  border-color: var(--accent);
}
button:focus-visible,
select:focus-visible,
input:focus-visible,
.viewport:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 1px;
}
.viewport:focus-visible {
  outline-offset: -3px;
}
.zoom {
  border-left: 1px solid var(--line);
  padding-left: 0.35rem;
}
.zoom button {
  background: var(--surface-muted);
}
.frame {
  position: relative;
  display: flex;
  min-height: 0;
  flex: 1;
  background: #091625;
  overflow: hidden;
}
.frame.unloaded {
  background: var(--surface-muted);
}
.viewport {
  flex: 1;
  min-width: 0;
  min-height: 0;
}
.viewport :global(.ol-viewport) {
  width: 100%;
  height: 100%;
}
.empty {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  text-align: center;
  color: var(--secondary-ink);
  background: var(--surface-muted);
  padding: 1rem;
  pointer-events: none;
}
.drawer {
  position: absolute;
  z-index: 2;
  top: 0.65rem;
  right: 0.65rem;
  width: min(18.5rem, calc(100% - 1.3rem));
  box-sizing: border-box;
  max-height: calc(100% - 1.3rem);
  overflow: auto;
  border: 1px solid var(--control-border);
  background: var(--surface);
  box-shadow: 0 8px 22px #050b1477;
  border-radius: 0.6rem;
  padding: 0 0.9rem 0.85rem;
}
header,
.ends {
  justify-content: space-between;
}
header {
  position: sticky;
  top: 0;
  background: var(--surface);
  padding: 0.4rem 0;
  border-bottom: 1px solid var(--line);
  margin-bottom: 0.4rem;
}
h3 {
  margin: 0;
  font-size: 0.92rem;
}
.drawer label {
  min-height: 2rem;
  cursor: pointer;
  gap: 0.5rem;
}
.drawer input {
  accent-color: var(--accent);
  width: 1rem;
  height: 1rem;
}
.measurement {
  border-top: 1px solid var(--line);
  padding-top: 0.35rem;
  color: var(--ink);
}
.drawer p {
  margin: 0.55rem 0 0;
}
.bar {
  border-radius: 0.25rem;
  height: 0.65rem;
  margin: 0.7rem 0 0.2rem;
}
.sea {
  background: linear-gradient(to right, #367a9e, #123460);
}
.ends {
  font-size: 0.74rem;
  color: var(--ink);
}
i {
  display: inline-block;
  width: 0.85rem;
  height: 0.85rem;
  vertical-align: middle;
  border-radius: 2px;
  margin-right: 0.45rem;
  border: 1px solid var(--control-border);
}
.inspector {
  height: 4.5rem;
  box-sizing: border-box;
  flex: none;
  padding: 0.4rem 0.8rem;
  border-top: 1px solid var(--line);
  gap: 0.65rem;
  color: var(--secondary-ink);
}
.inspector div[role="status"] {
  min-width: 0;
  flex: 1;
}
.readout {
  max-height: 3.55rem;
  overflow: auto;
  font-variant-numeric: tabular-nums;
}
.inspector strong,
.inspector :global(svg) {
  color: var(--link-ink);
}
@container (min-width: 43rem) and (max-width: 54rem) {
  .tools button :global(svg) {
    display: none;
  }
  .toolbar,
  .tools,
  .zoom {
    gap: 0.18rem;
  }
  .tools button,
  .zoom button {
    padding: 0 0.3rem;
  }
}
@container (max-width: 43rem) {
  .toolbar {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 0.25rem;
  }
  .map-view {
    grid-column: 1/-1;
  }
  .map-view label {
    flex: 1;
    max-width: 13rem;
  }
  select {
    width: 100%;
  }
}
@container (max-width: 32rem) {
  .toolbar {
    padding: 0.4rem;
  }
  .tools button {
    padding: 0.25rem;
  }
  .tools button :global(svg) {
    display: none;
  }
  .zoom {
    gap: 0;
    padding-left: 0.15rem;
  }
}
@container (max-width: 24rem) {
  .tools button span {
    position: absolute;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
  }
  .tools button :global(svg) {
    display: block;
  }
  .tools button {
    padding: 0.45rem;
  }
}
</style>
