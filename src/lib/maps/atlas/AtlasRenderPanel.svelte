<script lang="ts">
import { onDestroy, onMount } from "svelte";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  project,
  ATLAS_PROGRESS_EVENT,
  type AtlasJobStatus,
  type AtlasRenderCapabilities,
  type AtlasRenderRequest,
} from "$lib/project/client";
import type { MapLayerDefinition } from "../native-vector/types";
import MapLayerVisibilityList from "../MapLayerVisibilityList.svelte";
import { ATLAS_DETAIL_ALGORITHM_VERSION, atlasStyleLabel, isAtlasLayerEnabledByDefault } from "./constants.ts";
import {
  type ExportSelection,
  layerSelection,
  presetSelection,
  terrainLayers,
  toggleLayer,
  TERRAIN_SELECTION_VERSION,
  type LayerRow,
} from "./layer-selection.ts";
import { fitMercatorSize, mercatorHeight } from "./export-size.ts";
import { ORBITAL_MONTHS, TERRAIN_IMAGERY_STYLE_ID } from "./terrain-vectors.ts";

let {
  mapId,
  epochOffsetYears = 0,
  seed = null,
  viewerLayers = [],
  lastExportSelection = null,
  onlayerschange,
  onpresetssaved,
  onclose,
}: {
  mapId: string;
  epochOffsetYears?: number;
  seed?: AtlasRenderRequest | null;
  viewerLayers?: Pick<MapLayerDefinition, "id" | "name" | "defaultVisible">[];
  lastExportSelection?: ExportSelection | null;
  onpresetssaved?: (presets: AtlasRenderCapabilities["presets"]) => void;
  onlayerschange?: (selection: ExportSelection) => void;
  onclose?: () => void;
} = $props();

const PREVIEW_WIDTH = 1024;
const PREVIEW_HEIGHT = 512;
const PRESETS = [
  { label: "2K", width: 2048, height: 1024 },
  { label: "Print 4K", width: 4096, height: 2048 },
  { label: "Print 8K", width: 8192, height: 4096 },
] as const;
const EPOCH_MIN = -100_000;
const EPOCH_MAX = 100_000;
const EPOCH_STEP = 10;

const VIEWER_ROLE_ALIASES: Record<string, string[]> = {
  ocean: ["ocean"],
  ice: ["ice"],
  lakes: ["lakes"],
  rivers: ["rivers"],
  coastlines: ["islands", "coastlines"],
  contours: ["bathymetric-contours", "contours"],
  "tectonic-plates": ["tectonic-plates"],
  "tectonic-boundaries": ["tectonic-boundaries"],
  "volcanic-centers": ["volcanic-centers"],
  watersheds: ["watersheds"],
};

function viewerLayerName(atlasLayerId: string): string | null {
  const aliases = VIEWER_ROLE_ALIASES[atlasLayerId];
  if (!aliases || viewerLayers.length === 0) return null;
  const matched = viewerLayers.find((layer) => aliases.includes(layer.id));
  return matched?.name ?? null;
}

function viewerLayerEnabled(atlasLayerId: string): boolean | null {
  const aliases = VIEWER_ROLE_ALIASES[atlasLayerId];
  if (!aliases || viewerLayers.length === 0) return null;
  const matched = viewerLayers.filter((layer) => aliases.includes(layer.id));
  if (matched.length === 0) return null;
  // Hidden physical-map layers should not disable Atlas defaults.
  return matched.some((layer) => layer.defaultVisible) ? true : null;
}

function styleLabel(id: string) {
  return atlasStyleLabel(id);
}

let capabilities = $state<AtlasRenderCapabilities | null>(null);
let styleId = $state("daena-atlas-relief");
let widthPx = $state(2048);
let heightPx = $state(1024);
let dpi = $state(300);
let offsetYears = $state(0);
let seasonMonth = $state(0);
$effect(() => {
  if (!seed) offsetYears = epochOffsetYears;
});
let timeKind = $state<"physical-offset-year" | "calendar-year">("physical-offset-year");
let authoredYear = $state(1);
let presetName = $state("Atlas preset");
let layers = $state<LayerRow[]>([]);
let format = $state<AtlasRenderRequest["format"]>("png");
let useTerrain = $state(false);
const terrainStyle = $derived(capabilities?.terrainStyles.find((style) => style.styleId === styleId));
const selection = $derived(layerSelection(layers, [], useTerrain));
const streamsRequested = $derived(selection.activeLayerIds.includes("streams"));
let previewJob = $state<AtlasJobStatus | null>(null);
let exportJob = $state<AtlasJobStatus | null>(null);
let previewUrl = $state("");
let notice = $state("");
let busyPreview = $state(false);
let unlisten: UnlistenFn | undefined;
let previewTimer: ReturnType<typeof setTimeout> | undefined;
let pollTimer: ReturnType<typeof setInterval> | undefined;
let previewRequestId = "";
let exportRequestId = crypto.randomUUID();
let startingExport = $state(false);
let renderedRequest = $state("");
const exportChanged = $derived(
  exportJob?.state === "ready-to-save" && renderedRequest !== JSON.stringify(request(widthPx, heightPx)),
);
let seedProjection = $state<"equirectangular" | "web-mercator">("equirectangular");
let seedExtent = $state<AtlasRenderRequest["extent"] | null>(null);
let seedUnlock = $state(false);
const selectedMonth = $derived(terrainStyle?.fixedMonth ?? seasonMonth);
const outputSizes = $derived.by(() => {
  const extent = seedExtent;
  const sizes = PRESETS.map(({ label, width, height }) => ({
    label,
    width,
    height: extent ? mercatorHeight(extent, width, seedProjection) : seedProjection === "web-mercator" ? width : height,
  }));
  // A narrow split pane can be too tall even at the smallest preset width.
  if (extent && capabilities && sizes[0].height > capabilities.maxHeightPx) {
    return [
      { label: "Fit", ...fitMercatorSize(extent, sizes[0].width, capabilities.maxHeightPx, seedProjection) },
      ...sizes,
    ];
  }
  return sizes;
});
function exceedsBudget(width: number, height: number) {
  return Boolean(
    capabilities &&
    (width > capabilities.maxWidthPx ||
      height > capabilities.maxHeightPx ||
      width * height > capabilities.maxPixelCount),
  );
}
const oversized = $derived(exceedsBudget(widthPx, heightPx));

function isWorld(e: AtlasRenderRequest["extent"], projection: AtlasRenderRequest["projection"]) {
  const limit = projection === "web-mercator" ? 85_051_129 : 90_000_000;
  return (
    e.westLonMicro === -180_000_000 &&
    e.eastLonMicro === 180_000_000 &&
    e.northLatMicro === limit &&
    e.southLatMicro === -limit
  );
}
let region = $state<AtlasRenderRequest["extent"] | null>(null);
function changeView(value: string) {
  seedProjection = value.endsWith("web-mercator") ? "web-mercator" : "equirectangular";
  seedExtent = value.startsWith("region") ? region : null;
  seedUnlock = !!seedExtent;
  const size = outputSizes.find((s) => s.width === widthPx && !exceedsBudget(s.width, s.height)) ?? outputSizes[0];
  widthPx = size.width;
  heightPx = size.height;
  schedulePreview();
}
function applySeed(next: AtlasRenderRequest | null) {
  if (!next) return;
  styleId = next.styleId;
  widthPx = next.widthPx;
  heightPx = next.heightPx;
  dpi = next.dpi;
  format = next.format;
  offsetYears = next.offsetYears;
  seasonMonth = next.seasonMonth ?? 0;
  timeKind = next.timeKind;
  if (typeof next.authoredYear === "number") authoredYear = next.authoredYear;
  configureLayers(next.schemaVersion === TERRAIN_SELECTION_VERSION, next.activeLayerIds);
  seedProjection = next.projection;
  seedExtent = isWorld(next.extent, next.projection) ? null : next.extent;
  region = seedExtent;
  seedUnlock = next.unlockAspect;
  if (oversized && outputSizes[0].width < PRESETS[0].width) {
    widthPx = outputSizes[0].width;
    heightPx = outputSizes[0].height;
  }
}

function configureLayers(terrain: boolean, ids?: string[]) {
  if (!capabilities) return;
  useTerrain = Boolean(terrainStyle && (terrain || terrainStyle.terrainOnly));
  const choices = capabilities.layers
    .filter((layer) => !useTerrain || layer.role === "vector")
    .map((layer) => ({
      id: layer.id,
      name: viewerLayerName(layer.id) ?? layer.name,
      enabled: ids
        ? ids.includes(layer.id)
        : (viewerLayerEnabled(layer.id) ?? (layer.defaultVisible || isAtlasLayerEnabledByDefault(layer.id))),
    }));
  layers = useTerrain && terrainStyle ? [...terrainLayers(terrainStyle, ids), ...choices] : choices;
}

function changeStyle(id: string, terrain = true) {
  const previous = selection.activeLayerIds;
  styleId = id;
  // Across renderer changes keep authored overlays, and start new roles at their defaults.
  if (terrainStyle || useTerrain) {
    configureLayers(terrain);
    const authored = new Set(
      capabilities?.layers.filter((choice) => choice.role === "vector").map((choice) => choice.id),
    );
    layers = layers.map((row) => (authored.has(row.id) ? { ...row, enabled: previous.includes(row.id) } : row));
  }
  notifyLayerSelection();
  schedulePreview();
}

function notifyLayerSelection() {
  onlayerschange?.({ ...selection, styleId });
}

function parseEpochYears(raw: string) {
  const digits = raw.replace(/[^\d]/g, "");
  const value = digits ? Number(digits) : 0;
  return Math.min(EPOCH_MAX, value);
}

function clampEpoch(offset: number, step = 1) {
  const snapped = step > 1 ? Math.round(offset / step) * step : Math.round(offset);
  return Math.min(EPOCH_MAX, Math.max(EPOCH_MIN, snapped));
}

function setOffsetYears(next: number) {
  offsetYears = clampEpoch(next);
  schedulePreview();
}

function setOffsetYearsAbs(raw: string) {
  const magnitude = parseEpochYears(raw);
  setOffsetYears(offsetYears < 0 ? -magnitude : magnitude);
}

function exportBusy() {
  return Boolean(
    exportJob &&
    exportJob.state !== "ready-to-save" &&
    exportJob.state !== "saved" &&
    exportJob.state !== "failed" &&
    exportJob.state !== "cancelled",
  );
}

function formatEpoch(offset: number) {
  if (offset === 0) return "at epoch";
  if (offset < 0) return "years before epoch";
  return "years after epoch";
}

function previewDimensions(): { width: number; height: number } {
  const maxWidth = PREVIEW_WIDTH;
  const maxHeight = PREVIEW_HEIGHT;
  if (widthPx > 0 && heightPx > 0) {
    const aspect = widthPx / heightPx;
    let width = maxWidth;
    let height = Math.max(1, Math.round(width / aspect));
    if (height > maxHeight) {
      height = maxHeight;
      width = Math.max(1, Math.round(height * aspect));
    }
    return { width, height };
  }
  return { width: maxWidth, height: maxHeight };
}

function request(width: number, height: number): AtlasRenderRequest {
  return {
    ...selection,
    ...(useTerrain && selectedMonth ? { seasonMonth: selectedMonth } : {}),
    offsetYears,
    algorithmVersion: ATLAS_DETAIL_ALGORITHM_VERSION,
    level: "detailed",
    variant: 0,
    styleId,
    widthPx: width,
    heightPx: height,
    dpi,
    format,
    projection: seedProjection,
    extent: seedExtent ?? {
      westLonMicro: -180_000_000,
      southLatMicro: seedProjection === "web-mercator" ? -85_051_129 : -90_000_000,
      eastLonMicro: 180_000_000,
      northLatMicro: seedProjection === "web-mercator" ? 85_051_129 : 90_000_000,
    },
    unlockAspect: seedUnlock,
    timeKind,
    authoredYear: timeKind === "calendar-year" ? authoredYear : null,
    bindingRevision: null,
  };
}

function applyStatus(status: AtlasJobStatus) {
  if (status.mapEntityId !== mapId) return;
  if (status.kind === "preview") {
    if (status.requestId !== previewRequestId) return;
    previewJob = status;
    busyPreview = status.state !== "ready-to-save" && status.state !== "failed" && status.state !== "cancelled";
    if (status.previewToken && status.state === "ready-to-save") {
      previewUrl = convertFileSrc(status.previewToken);
    }
    if (status.error && status.state === "failed") notice = status.error;
  } else {
    if (status.requestId !== exportRequestId) return;
    exportJob = status;
    if (status.error && status.state === "failed") notice = status.error;
  }
  if (
    status.capturedContentGeneration != null &&
    status.currentContentGeneration != null &&
    status.currentContentGeneration > status.capturedContentGeneration
  ) {
    notice =
      "The project changed after this render. The image is from the captured generation. Render again to update.";
  }
}

async function loadCapabilities() {
  capabilities = await project.atlasCapabilities(mapId);
  if (!capabilities.supported) {
    notice = "This map provider does not support atlas rendering.";
    return;
  }
  styleId = capabilities.styles[0] ?? "daena-atlas-relief";
  if (capabilities.calendarBinding) {
    authoredYear = capabilities.calendarBinding.calendarReferenceYear;
  }
  if (seed) applySeed(seed);
  else if (lastExportSelection && capabilities.styles.includes(lastExportSelection.styleId)) {
    styleId = lastExportSelection.styleId;
    configureLayers(
      lastExportSelection.schemaVersion === TERRAIN_SELECTION_VERSION,
      lastExportSelection.activeLayerIds,
    );
  } else configureLayers(Boolean(terrainStyle));
  notifyLayerSelection();
  schedulePreview();
}

function schedulePreview() {
  if (!capabilities?.supported) return;
  previewRequestId = "";
  previewUrl = "";
  if (previewTimer) clearTimeout(previewTimer);
  previewTimer = setTimeout(() => {
    previewTimer = undefined;
    void runPreview();
  }, 280);
}

async function runPreview() {
  if (!capabilities?.supported) return;
  const id = crypto.randomUUID();
  previewRequestId = id;
  busyPreview = true;
  notice = "";
  try {
    const { width, height } = previewDimensions();
    const status = await project.atlasPreviewBegin(mapId, request(width, height), id);
    applyStatus(status);
  } catch (error) {
    if (id !== previewRequestId) return;
    busyPreview = false;
    notice = error instanceof Error ? error.message : String(error);
  }
}

async function runExport() {
  if (oversized || startingExport || exportBusy()) return;
  const snapshot = request(widthPx, heightPx);
  startingExport = true;
  notice = "";
  exportRequestId = crypto.randomUUID();
  exportJob = null;
  renderedRequest = JSON.stringify(snapshot);
  try {
    applyStatus(await project.atlasRenderBegin(mapId, snapshot, exportRequestId));
  } catch (error) {
    notice = error instanceof Error ? error.message : String(error);
  } finally {
    startingExport = false;
  }
}

async function saveExport() {
  if (exportJob?.state !== "ready-to-save" || exportChanged) return;
  try {
    const status = await project.atlasArtifactSave(exportJob.jobId);
    applyStatus(status);
    if (status.state === "saved") notice = `Saved atlas ${format.toUpperCase()}.`;
  } catch (error) {
    notice = error instanceof Error ? error.message : String(error);
  }
}

async function savePreset() {
  notice = "";
  try {
    const preset = {
      id: crypto.randomUUID(),
      name: presetName.trim() || "Atlas preset",
      time:
        timeKind === "calendar-year"
          ? { kind: "calendar-year", authoredYear }
          : { kind: "physical-offset-year", offsetYears },
      detail: { algorithmVersion: ATLAS_DETAIL_ALGORITHM_VERSION, level: "detailed", variant: 0 },
      style: { id: styleId, version: 1 },
      ...presetSelection(selection),
      ...(useTerrain && selectedMonth ? { seasonMonth: selectedMonth } : {}),
      viewport: seedExtent
        ? { kind: "region", projection: seedProjection, extent: seedExtent }
        : { kind: "world", projection: seedProjection },
      output: { widthPx, heightPx, dpi, format },
    };
    const fields = await project.listFields(mapId);
    const current = fields.find((field) => field.namespace === "maps" && field.key === "atlasPresets");
    const presets = Array.isArray((current?.value as { presets?: unknown[] } | undefined)?.presets)
      ? ([...(current?.value as { presets: unknown[] }).presets] as Record<string, unknown>[])
      : [];
    presets.push(preset);
    await project.setField({
      entity_id: mapId,
      namespace: "maps",
      key: "atlasPresets",
      value: { schemaVersion: 1, presets },
      revision: current?.revision ?? "",
    });
    capabilities = await project.atlasCapabilities(mapId);
    onpresetssaved?.(capabilities.presets);
    notice = "Saved atlas preset.";
  } catch (error) {
    notice = error instanceof Error ? error.message : String(error);
  }
}

async function applyPreset(id: string) {
  const fields = await project.listFields(mapId);
  const current = fields.find((field) => field.namespace === "maps" && field.key === "atlasPresets");
  const presets = (current?.value as { presets?: Array<Record<string, unknown>> } | undefined)?.presets ?? [];
  const preset = presets.find((item) => item.id === id);
  if (!preset) return;
  seasonMonth = preset.layerSelectionVersion === TERRAIN_SELECTION_VERSION ? Number(preset.seasonMonth ?? 0) : 0;
  const time = preset.time as { kind?: string; offsetYears?: number; authoredYear?: number } | undefined;
  if (time?.kind === "calendar-year" && typeof time.authoredYear === "number") {
    timeKind = "calendar-year";
    authoredYear = time.authoredYear;
  } else if (typeof time?.offsetYears === "number") {
    timeKind = "physical-offset-year";
    offsetYears = time.offsetYears;
  }
  const style = preset.style as { id?: string } | undefined;
  if (style?.id) styleId = style.id;
  const viewport = preset.viewport as
    { kind?: string; projection?: string; extent?: AtlasRenderRequest["extent"] } | undefined;
  if (
    viewport?.kind === "region" &&
    (viewport.projection === "web-mercator" || viewport.projection === "equirectangular") &&
    viewport.extent
  ) {
    seedExtent = viewport.extent;
    region = seedExtent;
    seedProjection = viewport.projection;
    seedUnlock = true;
  } else {
    // Earlier presets stored a world placeholder even when opened from a region.
    const world = viewport?.kind === "world" && preset.layerSelectionVersion === TERRAIN_SELECTION_VERSION;
    seedProjection = world
      ? viewport.projection === "web-mercator"
        ? "web-mercator"
        : "equirectangular"
      : (seed?.projection ?? "equirectangular");
    seedExtent = world ? null : (seed?.extent ?? null);
    seedUnlock = world ? false : (seed?.unlockAspect ?? false);
  }
  const output = preset.output as
    { widthPx?: number; heightPx?: number; dpi?: number; format?: AtlasRenderRequest["format"] } | undefined;
  format = output?.format ?? "png";
  if (typeof output?.widthPx === "number") widthPx = output.widthPx;
  if (seedExtent) heightPx = mercatorHeight(seedExtent, widthPx, seedProjection);
  else if (typeof output?.heightPx === "number") heightPx = output.heightPx;
  if (typeof output?.dpi === "number") dpi = output.dpi;
  configureLayers(
    preset.layerSelectionVersion === TERRAIN_SELECTION_VERSION,
    preset.activeLayerIds as string[] | undefined,
  );
  notifyLayerSelection();
  schedulePreview();
}

async function cancel(job: AtlasJobStatus | null) {
  if (!job) return;
  applyStatus(await project.atlasJobCancel(job.jobId));
}

onMount(() => {
  void loadCapabilities();
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Escape") onclose?.();
  };
  window.addEventListener("keydown", onKey);
  void listen<AtlasJobStatus>(ATLAS_PROGRESS_EVENT, (event) => applyStatus(event.payload)).then((fn) => {
    unlisten = fn;
  });
  pollTimer = setInterval(() => {
    const jobs = [previewJob, exportJob].filter((job): job is AtlasJobStatus => Boolean(job));
    for (const job of jobs) {
      void project
        .atlasJobStatus(job.jobId)
        .then(applyStatus)
        .catch(() => undefined);
    }
  }, 2000);
  return () => window.removeEventListener("keydown", onKey);
});

onDestroy(() => {
  unlisten?.();
  if (previewTimer) clearTimeout(previewTimer);
  if (pollTimer) clearInterval(pollTimer);
  if (previewJob) void project.atlasArtifactDiscard(previewJob.jobId).catch(() => undefined);
  if (exportJob) {
    void project.atlasArtifactDiscard(exportJob.jobId).catch(() => undefined);
    void project.atlasJobCancel(exportJob.jobId).catch(() => undefined);
  }
});
</script>

<div class="atlas-modal" role="dialog" aria-modal="true" aria-label="Export atlas">
  <button type="button" class="atlas-backdrop" aria-label="Close export" onclick={() => onclose?.()}></button>
  <section class="atlas-panel">
    <header>
      <div>
        <span>ATLAS EXPORT</span>
        <strong>Render atlas map</strong>
      </div>
      <button type="button" onclick={() => onclose?.()}>Close</button>
    </header>
    <div class="preview-frame">
      {#if previewUrl}
        <img src={previewUrl} alt="Atlas preview" />
      {:else}
        <div class="preview-empty">Preview will appear here</div>
      {/if}
      {#if busyPreview || (previewJob && previewJob.state !== "ready-to-save" && previewJob.state !== "failed" && previewJob.state !== "cancelled")}
        <div class="map-busy" role="status">
          <strong>{previewJob?.stage ?? "Rendering preview…"}</strong>
          {#if previewJob}<span>{previewJob.completed} / {previewJob.total}</span>{/if}
        </div>
      {/if}
    </div>
    {#if terrainStyle}
      <div class="preview-note">
        {#if useTerrain}
          {seedExtent ? "Regional" : "World"}
          {styleLabel(styleId)} uses Studio terrain and saved overlays. Detail follows the output scale up to zoom 12. Streams
          appear from zoom 8.
          {#if format !== "png"}Terrain is a raster with vector paths and label outlines.{/if}
        {:else}
          Preview and export use the older terrain renderer.
          {#if format !== "png"}Legacy exports embed a flattened image.{/if}
          {#if styleId === TERRAIN_IMAGERY_STYLE_ID}Imagery prints in Elevation colours.{/if}
          {#if streamsRequested}Studio streams are saved in presets but omitted from the image.{/if}
          River paths, shorelines and detail can differ from Studio.
        {/if}
        {#if !terrainStyle.terrainOnly}<button type="button" onclick={() => changeStyle(styleId, !useTerrain)}>
            {useTerrain ? "Use legacy export layers" : "Use Studio layer defaults"}
          </button>{/if}
      </div>
    {/if}
    {#if useTerrain}
      <label
        >Season
        <select
          aria-label="Export season"
          disabled={Boolean(terrainStyle?.fixedMonth)}
          value={String(selectedMonth)}
          onchange={(event) => {
            seasonMonth = Number(event.currentTarget.value);
            schedulePreview();
          }}>
          <option value="0">Annual overview</option>
          {#each ORBITAL_MONTHS as label, i}
            <option value={String(i + 1)}>{label}</option>
          {/each}
        </select>
      </label>
    {/if}
    <div class="epoch-control" aria-label="World epoch">
      <input
        type="range"
        min={EPOCH_MIN}
        max={EPOCH_MAX}
        step={EPOCH_STEP}
        value={offsetYears}
        aria-label="Epoch offset"
        oninput={(event) => setOffsetYears(clampEpoch(Number(event.currentTarget.value), EPOCH_STEP))} />
      <input
        class="epoch-year"
        type="text"
        inputmode="numeric"
        autocomplete="off"
        spellcheck="false"
        value={Math.abs(offsetYears).toLocaleString("en-US")}
        aria-label="Years from epoch"
        onchange={(event) => setOffsetYearsAbs(event.currentTarget.value)} />
      <span>{formatEpoch(offsetYears)}</span>
    </div>
    {#if capabilities?.timeModes.includes("calendar-year")}
      <label>
        Time mode
        <select bind:value={timeKind} onchange={() => schedulePreview()}>
          <option value="physical-offset-year">Physical offset</option>
          <option value="calendar-year">Authored year</option>
        </select>
      </label>
      {#if timeKind === "calendar-year"}
        <label>
          Authored year
          <input type="number" bind:value={authoredYear} oninput={() => schedulePreview()} />
        </label>
      {/if}
    {/if}
    {#if (capabilities?.presets.length ?? 0) > 0}
      <label>
        Preset
        <select
          aria-label="Export preset"
          onchange={(event) => {
            void applyPreset(event.currentTarget.value);
            event.currentTarget.value = "";
          }}>
          <option value="">Apply a saved preset</option>
          {#each capabilities?.presets ?? [] as preset}
            <option value={preset.id}>{preset.name}</option>
          {/each}
        </select>
      </label>
    {/if}
    <div class="style-row">
      <label>
        Style
        <select value={styleId} onchange={(event) => changeStyle(event.currentTarget.value)}>
          {#each capabilities?.styles ?? [] as id}
            <option value={id}>{styleLabel(id)}</option>
          {/each}
        </select>
      </label>
      <input bind:value={presetName} aria-label="Preset name" placeholder="Preset name" />
      <button type="button" disabled={!capabilities?.supported} onclick={() => void savePreset()}>Save preset</button>
    </div>
    <MapLayerVisibilityList
      variant="studio"
      defaultCollapsed
      {layers}
      onToggle={(id) => {
        layers = toggleLayer(layers, id);
        notifyLayerSelection();
        schedulePreview();
      }} />
    <div class="output-row">
      <label>
        Export size
        <select
          onchange={(event) => {
            const preset = outputSizes[Number(event.currentTarget.value)];
            if (!preset) return;
            widthPx = preset.width;
            heightPx = preset.height;
            schedulePreview();
          }}>
          {#each outputSizes as preset, index}
            <option
              value={index}
              disabled={exceedsBudget(preset.width, preset.height)}
              selected={preset.width === widthPx}>{preset.label} ({preset.width}×{preset.height})</option>
          {/each}
        </select>
      </label>
      <label>
        Print view
        <select
          aria-label="Print view"
          value={(seedExtent ? "region-" : "world-") + seedProjection}
          onchange={(event) => changeView(event.currentTarget.value)}>
          <option value="world-equirectangular">World · Equirectangular</option>
          <option value="world-web-mercator">World · Web Mercator</option>
          {#if region}
            <option
              value="region-web-mercator"
              disabled={region.northLatMicro > 85_051_129 || region.southLatMicro < -85_051_129}
              >Region · Web Mercator</option>
            <option value="region-equirectangular">Region · Equirectangular</option>
          {/if}
        </select>
      </label>
      <label>
        File format
        <select
          aria-label="Export format"
          value={format}
          onchange={(event) => {
            format = event.currentTarget.value as AtlasRenderRequest["format"];
          }}>
          {#each capabilities?.formats ?? ["png", "svg", "pdf"] as type}
            <option value={type}>{type.toUpperCase()}</option>
          {/each}
        </select>
      </label>
      <label>
        DPI metadata
        <input type="number" min="72" max="2400" bind:value={dpi} />
        <small>{(widthPx / dpi).toFixed(2)} × {(heightPx / dpi).toFixed(2)} in</small>
      </label>
    </div>
    {#if exportJob}
      <p class="status" role="status">Export · {exportJob.state} · {exportJob.stage}</p>
    {/if}
    {#if oversized}
      <p class="notice" role="alert">This size exceeds the export limit. Choose a smaller size or a wider view.</p>
    {/if}
    {#if exportChanged}
      <p class="notice" role="status">Export settings changed. Render again to save this view.</p>
    {/if}
    {#if notice}<p class="notice">{notice}</p>{/if}
    <div class="actions">
      <button
        type="button"
        class="primary"
        disabled={!capabilities?.supported || oversized || startingExport || exportBusy()}
        onclick={() => void runExport()}>Render</button>
      <button type="button" onclick={() => void cancel(exportJob ?? previewJob)}>Cancel render</button>
      <button
        type="button"
        disabled={exportJob?.state !== "ready-to-save" || exportChanged}
        onclick={() => void saveExport()}>Save</button>
    </div>
  </section>
</div>

<style>
.atlas-modal {
  position: fixed;
  inset: 0;
  z-index: 20;
  display: grid;
  place-items: center;
  padding: 1.5rem;
}
.atlas-backdrop {
  position: absolute;
  inset: 0;
  border: 0;
  border-radius: 0;
  background: rgb(8 14 12 / 62%);
  cursor: pointer;
}
.atlas-panel {
  position: relative;
  z-index: 1;
  display: grid;
  gap: 10px;
  width: min(52rem, 100%);
  max-height: calc(100vh - 3rem);
  overflow: auto;
  padding: 12px 16px;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 12px;
  background: #1b2822;
  color: #edf2ec;
  font: 13px/1.4 system-ui;
  box-shadow: 0 16px 48px rgb(0 0 0 / 45%);
}
header {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 12px;
}
header div {
  display: grid;
  gap: 2px;
}
header span {
  font-size: 10px;
  letter-spacing: 0.12em;
  color: #b8c8bc;
}
.preview-frame {
  position: relative;
  height: 320px;
  background: #101814;
  border-radius: 8px;
  overflow: hidden;
}
img,
.preview-empty {
  width: 100%;
  height: 100%;
  object-fit: contain;
}
.preview-empty {
  display: grid;
  place-items: center;
  color: #b8c8bc;
}
.preview-note {
  margin: 0;
  color: var(--theme-neutral-text-muted, #aebdb1);
  font-size: 12px;
}
.map-busy {
  position: absolute;
  inset: 0;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 0.3rem;
  pointer-events: none;
  color: #f7f0e5;
  text-align: center;
  text-shadow: 0 1px 8px rgb(0 0 0 / 75%);
}
.map-busy strong {
  font: 600 1.05rem/1.3 inherit;
}
.map-busy span {
  color: #d9d0c3;
  font-size: 0.8rem;
}
.epoch-control {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
}
.epoch-control input[type="range"] {
  width: 140px;
  accent-color: #d5ab6c;
}
.epoch-year {
  width: 5.4em;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 6px;
  padding: 4px 5px;
  background: #0f1a16;
  color: #edf2ec;
  font: 12px system-ui;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.style-row {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 8px;
}
.output-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  align-items: start;
  gap: 8px;
}
.style-row select,
.style-row input {
  box-sizing: border-box;
  height: 2.25rem;
  min-width: 10rem;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 6px;
  padding: 0 10px;
  background: #0f1a16;
  color: #edf2ec;
  font: 12px system-ui;
}
.style-row label {
  flex: 1 1 12rem;
  min-width: 0;
}
.output-row label {
  flex: 1 1 12rem;
  min-width: 0;
}
.output-row select,
.output-row input[type="number"] {
  box-sizing: border-box;
  height: 2.25rem;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 6px;
  padding: 0 8px;
  background: #0f1a16;
  color: #edf2ec;
  font: 12px system-ui;
}
.output-row small {
  color: var(--theme-neutral-text-muted, #aebdb1);
}
label {
  display: grid;
  gap: 4px;
}
label select,
label input[type="number"] {
  min-width: 0;
  width: 100%;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
button {
  border: 0;
  border-radius: 7px;
  padding: 8px 10px;
  background: #31443b;
  color: #edf2ec;
  font: 700 12px system-ui;
  cursor: pointer;
}
button.primary,
button:disabled {
  background: #d5ab6c;
  color: var(--brass-ink);
}
button:disabled {
  opacity: 0.45;
}
.notice,
.status {
  margin: 0;
  color: #d8e3d9;
}
</style>
