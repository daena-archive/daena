<script lang="ts">
import { onMount, untrack } from "svelte";
import { newVectorLayer, type MapDocument } from "../editor";
import { coordinateSpaceFromDescriptor } from "../editor/coordinate-space";
import {
  copyLayers,
  copyPlacementError,
  fileBounds,
  fitPlacement,
  identity,
  importSpace,
  prepareImport,
  transformBounds,
  transformFeatures,
  imageBytes,
  type ImportFile,
  type ImportPlan,
  type Placement,
} from "./imports";
import { preview } from "./model";
import MapPreview from "./MapPreview.svelte";
let {
  file,
  copyTargets,
  targetId,
  chooseTarget,
  target,
  destination,
  urls,
  accept,
  cancel,
}: {
  file: ImportFile;
  copyTargets: { id: string; name: string; linked: boolean }[];
  targetId: string;
  chooseTarget: (id: string) => void;
  target: MapDocument | null;
  destination: string;
  urls: ReadonlyMap<string, string>;
  accept: (plan: ImportPlan) => Promise<void>;
  cancel: () => void;
} = $props();

const copy = $derived(file.kind === "geojson" ? file.copy : undefined);
const bounds = $derived(fileBounds(file));
let coordinates = $state("local");
const space = $derived(
  target
    ? coordinateSpaceFromDescriptor(target.descriptor)
    : (copy?.space ?? importSpace(file, bounds, coordinates === "geographic")),
);
const down = $derived(space.kind === "image");
const first = untrack(() => {
  if (file.kind === "position") {
    const [x, y, r] = file.ref.extent;
    return { x, y, scale: (r - x) / file.width, flip: false };
  }
  return file.kind === "image" && target ? fitPlacement(bounds, space, false) : identity;
});
let placement = $state<Placement>({ ...first });
let opacity = $state(untrack(() => (file.kind === "position" ? file.ref.opacity : 1)));
let locked = $state(untrack(() => file.kind === "image"));
let url = $state(untrack(() => (file.kind === "position" ? file.url : "")));
let busy = $state(false);
let error = $state("");
let dialog: HTMLDialogElement;
let svg: SVGSVGElement;
let gesture: { start: DOMPoint; p: Placement; resize: boolean } | undefined;
const shapeCounts = $derived.by(() => {
  const counts = new Map<string, number>();
  if (file.kind === "geojson")
    for (const feature of file.collection.features) {
      const kind = feature.geometry.type;
      counts.set(kind, (counts.get(kind) ?? 0) + 1);
    }
  return [...counts].map(([kind, count]) => count + " " + kind).join(" · ");
});
const box = $derived(transformBounds(bounds, placement));
const valid = $derived(box.every(Number.isFinite) && placement.scale > 0);
const placementError = $derived(copy ? copyPlacementError(copy, space, placement) : "");
const adjust = $derived(!!target && !(copy && (copy.space.kind === "geographic" || space.kind === "geographic")));
const outside = $derived(
  !!copy &&
    (box[0] < space.extent[0] - 1e-6 ||
      box[1] < space.extent[1] - 1e-6 ||
      box[2] > space.extent[2] + 1e-6 ||
      box[3] > space.extent[3] + 1e-6),
);
function describe(space: import("../../../../packages/plugin-sdk/src/maps").MapCoordinateSpace) {
  return space.kind === "image"
    ? "Image pixels · Y down"
    : space.kind === "geographic"
      ? "Longitude / latitude · Y up"
      : space.units.label + " · Y up";
}
function withoutImage(source: ReadonlyMap<string, string>, id: string) {
  const next = new Map(source);
  next.delete(id);
  return next;
}
const backdrop = $derived(
  preview(
    target ?? {
      descriptor: { schemaVersion: 1, provider: { id: "daena-openlayers" }, coordinateSpace: space },
      collection: { type: "FeatureCollection", features: [] },
      layers: [],
    },
    file.kind === "position" ? withoutImage(urls, file.ref.assetId) : urls,
  ),
);
const layer = newVectorLayer("Preview");
const overlay = $derived(
  file.kind === "geojson" && valid
    ? preview({
        descriptor: { schemaVersion: 1, provider: { id: "daena-openlayers" }, coordinateSpace: space },
        layers: copy?.layers ?? [{ ...layer, id: file.collection.features[0].properties.daena.layerId }],
        collection: {
          type: "FeatureCollection",
          features: transformFeatures(file.collection.features.slice(0, 500), placement),
        },
      })
    : null,
);
const handle = $derived((space.extent[2] - space.extent[0]) / 70);

function pointer(e: PointerEvent) {
  return new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM()!.inverse());
}
function start(e: PointerEvent) {
  if (!adjust || busy || !valid) return;
  svg.setPointerCapture(e.pointerId);
  gesture = { start: pointer(e), p: { ...placement }, resize: (e.target as Element).hasAttribute("data-resize") };
}
function move(e: PointerEvent) {
  if (!gesture) return;
  const { start, p, resize } = gesture;
  const point = pointer(e),
    dx = point.x - start.x,
    dy = (point.y - start.y) * (down ? 1 : -1);
  if (resize) {
    const scale = Math.max(0.000001, p.scale + dx / Math.max(1, bounds[2] - bounds[0]));
    const anchor = p.flip ? -bounds[3] : bounds[1];
    placement = { ...p, scale, x: p.x + (p.scale - scale) * bounds[0], y: p.y + (p.scale - scale) * anchor };
  } else placement = { ...p, x: p.x + dx, y: p.y + dy };
}
async function submit() {
  if (!valid || busy || placementError || outside) return;
  busy = true;
  error = "";
  try {
    const plan = await prepareImport(file, target, space, placement, locked, opacity);
    await accept(plan);
  } catch (cause) {
    error = String(cause);
  } finally {
    busy = false;
  }
}
onMount(() => {
  dialog.showModal();
  if (file.kind === "image")
    url = URL.createObjectURL(new Blob([imageBytes(file.image)], { type: file.image.mimeType }));
  return () => {
    if (url && file.kind === "image") URL.revokeObjectURL(url);
    dialog.close();
  };
});
</script>

<dialog
  bind:this={dialog}
  class:copying={!!copy}
  aria-label={copy ? "Copy to frame" : "Import into canvas"}
  oncancel={(e) => {
    e.preventDefault();
    if (!busy) cancel();
  }}>
  <h2>{copy ? "Copy to frame" : file.name}</h2>
  {#if copy}
    <p>From <strong>{copy.source}</strong> · {describe(copy.space)}</p>
    <span class="info">{copy.layers.map((layer) => layer.name).join(" · ")} · </span>
  {/if}
  <span class="info">{file.kind !== "geojson" ? file.width + " × " + file.height + " pixels" : shapeCounts}</span>
  {#if copy}
    <label
      >Destination
      <select
        aria-label="Copy destination"
        value={targetId}
        disabled={busy}
        onchange={(event) => chooseTarget(event.currentTarget.value)}>
        {#each copyTargets as item (item.id)}
          <option value={item.id}>{item.name}{item.linked ? " · Linked" : ""}</option>
        {/each}
      </select>
    </label>
    <p>
      {describe(space)} · {copyTargets.find((item) => item.id === targetId)?.linked
        ? "Save this map to update all its placements."
        : "Saves with the canvas."}
    </p>
    <div class="copy-note">
      <strong
        >New {copy.layers.length === 1 ? "layer" : "layers"} · {copyLayers(copy, target, locked)
          .map((layer) => layer.name)
          .join(" · ")}</strong>
      Independent shapes and layers get new IDs. Lore links stay with the originals.
    </div>
  {:else}
    <p>Destination <strong>{destination}</strong> · {describe(space)}</p>
  {/if}
  <svg
    bind:this={svg}
    viewBox={backdrop.viewBox}
    aria-label="Placement preview"
    role="img"
    class:interactive={adjust}
    onpointerdown={start}
    onpointermove={move}
    onpointerup={() => (gesture = undefined)}
    onpointercancel={() => (gesture = undefined)}>
    <MapPreview image={{ ...backdrop, paths: [] }} />
    {#if valid}
      {@const y = down ? box[1] : -box[3]}
      {#if file.kind !== "geojson" && url}
        <image href={url} x={box[0]} {y} width={box[2] - box[0]} height={box[3] - box[1]} {opacity} />
      {/if}
      <g opacity={copy ? 0.5 : 1}><MapPreview image={{ ...backdrop, images: [] }} /></g>
      {#if overlay && !placementError}<g class:incoming={!!copy}><MapPreview image={overlay} /></g>{/if}
      {#if adjust}
        <rect
          x={box[0]}
          {y}
          width={box[2] - box[0]}
          height={box[3] - box[1]}
          fill="none"
          stroke="#277fca"
          vector-effect="non-scaling-stroke"
          stroke-dasharray="4 3" />
        {#if box[2] > box[0]}
          <circle
            data-resize
            cx={box[2] - handle}
            cy={(down ? box[3] : -box[1]) - handle}
            r={handle}
            fill="#277fca"
            style="cursor:nwse-resize" />
        {/if}
      {/if}
    {/if}
  </svg>
  <small
    >Source bounds · {bounds.join(", ")}{file.kind === "geojson" && file.collection.features.length > 500
      ? " · Preview shows 500 shapes"
      : ""}</small>
  {#if copy}
    {#if !placementError}<small class="preview-key">Blue marks the copy. Original styles are preserved.</small>{/if}
    {#if placementError}<p role="alert">{placementError}</p>
    {:else}
      <small>Placed bounds · {box.map((n) => Number(n.toFixed(3))).join(", ")}</small>
      {#if outside}<p role="alert">Outside the destination map. Adjust placement or choose another frame.</p>{/if}
      {#if adjust && (copy.space.kind === "image") !== down}<p>
          Y runs in opposite directions. Use Flip Y to preserve orientation.
        </p>{/if}
    {/if}
  {/if}
  {#if !target && file.kind === "geojson" && !copy}
    <label
      >Coordinates
      <select value={coordinates} onchange={(event) => (coordinates = event.currentTarget.value)}>
        <option value="local">Local world units</option>
        <option value="geographic">Longitude / latitude (EPSG:4326)</option>
      </select>
    </label>
  {/if}
  {#if adjust}
    <div class="row">
      <button disabled={busy} onclick={() => (placement = { ...identity })}>Keep coordinates</button>
      <button disabled={busy} onclick={() => (placement = fitPlacement(bounds, space, placement.flip))}
        >Fit to map</button>
      {#if file.kind === "geojson"}
        <label
          ><input
            type="checkbox"
            checked={placement.flip}
            onchange={() =>
              (placement = {
                ...placement,
                flip: !placement.flip,
                y: placement.y + (placement.flip ? -1 : 1) * (bounds[1] + bounds[3]) * placement.scale,
              })} />Flip Y</label>
      {/if}
    </div>
    <div class="row numbers">
      <label>Scale<input type="number" step="any" min="0" bind:value={placement.scale} /></label>
      <label>X offset<input type="number" step="any" bind:value={placement.x} /></label>
      <label>Y offset<input type="number" step="any" bind:value={placement.y} /></label>
    </div>
    <small
      >Drag to position or use the blue handle to resize. Only incoming content moves. {file.kind === "geojson"
        ? "Alignment changes coordinates without reprojecting."
        : ""}</small>
  {/if}
  {#if file.kind !== "geojson"}
    <label
      >Opacity <input type="range" min="0" max="1" step=".05" bind:value={opacity} />
      {Math.round(opacity * 100)}%</label>
  {/if}
  <label
    ><input type="checkbox" bind:checked={locked} />{file.kind !== "geojson"
      ? "Lock background"
      : copy
        ? "Lock copied layers"
        : "Lock imported layer"}</label>
  {#if error}<p role="alert">{error}</p>{/if}
  <footer>
    <button disabled={busy} onclick={cancel}>Cancel</button>
    <button class="primary" disabled={busy || !valid || !!placementError || outside} onclick={() => void submit()}
      >{busy
        ? "Checking…"
        : copy
          ? target
            ? "Copy into frame"
            : "Create independent frame"
          : !target
            ? "Create frame"
            : file.kind === "position"
              ? "Apply placement"
              : file.kind === "image"
                ? "Add background"
                : "Add layer"}</button>
  </footer>
</dialog>

<style>
dialog {
  width: min(490px, 88vw);
  max-height: 88vh;
  overflow: auto;
  padding: 20px 22px;
  color: var(--theme-neutral-text, #263932);
  background: var(--surface);
  border: 1px solid var(--theme-neutral-border, #cdd7d2);
  border-radius: 16px;
  box-shadow: 0 14px 52px #14292335;
  font-size: 13px;
}
dialog::backdrop {
  background: #0f211d55;
}
h2 {
  font-size: 17px;
  margin: 0 0 4px;
  overflow-wrap: anywhere;
}
.incoming :global(path) {
  stroke: #1678c5;
  stroke-width: 2;
  opacity: 1;
}
.incoming :global(path:not([fill="none"])) {
  fill: #208bef;
  fill-opacity: 0.22;
}
.preview-key {
  color: var(--theme-neutral-text, #263932);
}
.copy-note strong {
  display: block;
  margin-bottom: 3px;
  overflow-wrap: anywhere;
}
.copy-note {
  padding: 9px 12px;
  line-height: 1.45;
  background: var(--theme-success-bg, #e1efe9);
  border-radius: 7px;
}
select {
  max-width: 100%;
}
p {
  overflow-wrap: anywhere;
}
.info,
small {
  opacity: 0.76;
  overflow-wrap: anywhere;
}
svg {
  display: block;
  width: 100%;
  height: clamp(110px, 27vh, 260px);
  background: #87999420;
  border: 1px solid #84908755;
  border-radius: 7px;
  margin: 10px 0;
  touch-action: none;
}
.interactive {
  cursor: move;
}
label,
.row,
footer {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}
.row label {
  margin: 0;
}
.numbers label {
  flex: 1;
  min-width: 70px;
}
.numbers input {
  width: 100%;
  min-width: 0;
}
input,
select,
button {
  font: inherit;
  color: inherit;
}
select,
button,
input[type="number"] {
  --control-min-height: 32px;
  padding: 7px 9px;
  background: var(--surface);
  border: 1px solid var(--theme-neutral-border, #cdd7d2);
  border-radius: 7px;
}
button {
  cursor: pointer;
}
button:disabled {
  opacity: 0.5;
}
small {
  display: block;
  margin: 8px 0;
}
footer {
  justify-content: flex-end;
}
.copying {
  width: min(530px, 88vw);
  padding-bottom: 0;
}
.copying footer {
  position: sticky;
  bottom: 0;
  background: var(--surface);
  padding: 10px 0 14px;
  margin-top: 8px;
  border-top: 1px solid var(--theme-neutral-border, #cdd7d2);
}
.copying svg {
  height: clamp(120px, 23vh, 235px);
}
.copying p {
  margin: 8px 0;
}
.copying small {
  margin: 5px 0;
}
.copying .row {
  margin-top: 8px;
}
.copying .row label {
  margin: 0;
}
.primary {
  color: var(--surface);
  background: var(--theme-neutral-text, #263932);
}
[role="alert"] {
  color: var(--danger, #b64336);
  overflow-wrap: anywhere;
}
</style>
