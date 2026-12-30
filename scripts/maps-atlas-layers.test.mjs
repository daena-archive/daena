import assert from "node:assert/strict";
import Feature from "ol/Feature.js";
import { fromLonLat } from "ol/proj.js";
import { drawnRegion } from "../src/lib/maps/atlas/drawn-region.ts";
import { flowVectorStyle, riverVectorStyle, streamVectorStyle } from "../src/lib/maps/atlas/terrain-vectors.ts";
import { layerSelection, presetSelection, terrainLayers, toggleLayer } from "../src/lib/maps/atlas/layer-selection.ts";

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { checkReviewActions, loadControlStyles } from "./control-styles.mjs";

import { visibleTile, studioTileLoader, prefetchTiles } from "../src/lib/maps/atlas/tile-requests.ts";
import TileState from "ol/TileState.js";
import VectorTile from "ol/VectorTile.js";
import GeoJSON from "ol/format/GeoJSON.js";

{
  assert.deepEqual(prefetchTiles(1, 0, 0, 0, 0), []);
  assert.deepEqual(prefetchTiles(2, -1, 0, 0, 0), [
    [0, 1],
    [1, 1],
  ]);
  const ring = prefetchTiles(4, 3, 4, 1, 2);
  assert.equal(ring.length, 8);
  assert.ok(ring.every(([x, y]) => ![0, 3].includes(x) || ![1, 2].includes(y)));
  const saved = globalThis.fetch;
  const session = new AbortController();
  const loadTile = () =>
    new VectorTile([1, 0, 0], TileState.IDLE, "test", new GeoJSON(), studioTileLoader(session.signal, true));
  try {
    let calls = 0;
    globalThis.fetch = async () => new Response(null, { status: ++calls === 1 ? 503 : 200 });
    assert.ok((await visibleTile("test", session.signal)).ok);
    assert.equal(calls, 2);
    for (const [status, total] of [
      [404, 1],
      [409, 1],
      [500, 1],
      [429, 4],
    ]) {
      calls = 0;
      globalThis.fetch = async () => {
        calls++;
        return new Response(null, { status });
      };
      await assert.rejects(visibleTile("test", session.signal), /unavailable/);
      assert.equal(calls, total);
    }
    const data = JSON.stringify({
      type: "FeatureCollection",
      features: [{ type: "Feature", geometry: { type: "Point", coordinates: [36, 0] }, properties: {} }],
    });
    globalThis.fetch = async () => new Response(data);
    const live = loadTile();
    live.load();
    await new Promise((done) => setImmediate(done));
    assert.equal(live.getState(), TileState.LOADED);
    assert.ok(live.getFeatures()[0].getGeometry().getCoordinates()[0] > 4e6);
    for (const close of [false, true]) {
      let signal, finish;
      globalThis.fetch = (_, options) => {
        signal = options.signal;
        return new Promise((resolve) => {
          finish = resolve;
        });
      };
      const stale = loadTile();
      stale.load();
      if (close) session.abort();
      else stale.release();
      assert.equal(signal.aborted, true);
      finish(new Response(data));
      await new Promise((done) => setImmediate(done));
      assert.equal(stale.getState(), TileState.EMPTY);
      assert.equal(stale.getFeatures(), null);
    }
  } finally {
    globalThis.fetch = saved;
  }
}

const windStyle = flowVectorStyle("#edae4c");
const windLine = new Feature({ width_tenths: 16 });
assert.equal(windStyle(windLine).getStroke().getWidth(), 1.6);
assert.equal(windStyle(windLine).getStroke().getColor(), "#edae4c");
windLine.set("width_tenths", 48);
assert.equal(windStyle(windLine).getStroke().getWidth(), 4.8);

const riverStyle = riverVectorStyle(
  false,
  () => 12,
  (id) => (id === "river:c7" ? "North Fork" : ""),
);
const reach = new Feature({ id: "river:c7", strahler_order: 5, projected_width_m: 400, mean_depth_m: 3 });
const [margin, main] = riverStyle(reach, 20);
assert.equal(margin.getStroke().getWidth(), 20);
assert.equal(main.getStroke().getWidth(), 15.2);
assert.equal(main.getText().getText(), "North Fork");
assert.deepEqual(main.getStroke().getColor(), [43, 93, 113, 1]);
assert.ok(main.getZIndex() > margin.getZIndex());
assert.equal(riverStyle(reach, 320).getStroke().getWidth(), 1.25);
reach.set("bank_fraction", 0.5);
assert.equal(riverStyle(reach, 20)[1].getStroke().getWidth(), 17.6);
reach.set("bank_fraction", 0);
const mouth = riverStyle(reach, 20);
assert.equal(mouth.getStroke().getWidth(), 20);
assert.equal(mouth.getZIndex(), main.getZIndex());
assert.equal(
  riverStyle(new Feature({ strahler_order: 1 }), 100)
    .getStroke()
    .getWidth(),
  0.85,
);

for (const [source, color] of [
  ["lake-outlet", "#1a849c"],
  ["glacier-melt", "#48becf"],
]) {
  reach.set("source", source);
  assert.equal(riverStyle(reach, 20).getStroke().getColor(), color);
}
assert.equal(
  streamVectorStyle(false, () => 10)(reach, 20)
    .getStroke()
    .getColor(),
  "rgba(72, 190, 207, 0.7)",
);

const imagery = {
  styleId: "daena-atlas-imagery",
  maxZoom: 12,
  layers: [
    "rivers",
    "streams",
    "coastlines",
    "lakes",
    "contours",
    "graticule",
    "ice-edge",
    "wind",
    "ocean-currents",
    "sea-temperature",
  ].map((id) => ({
    id,
    name: id,
    role: id,
    defaultVisible: ["rivers", "streams"].includes(id),
  })),
};
const elevation = {
  ...imagery,
  styleId: "daena-atlas-relief",
  layers: imagery.layers
    .filter((l) => l.id !== "sea-temperature")
    .map((layer) => ({
      ...layer,
      defaultVisible: !["ice-edge", "wind", "graticule", "ocean-currents"].includes(layer.id),
    })),
};
const rain = {
  ...elevation,
  styleId: "daena-atlas-precipitation",
  legend: {
    title: "Precipitation",
    unit: "mm/orbit",
    stops: [
      ["0", [200, 155, 120]],
      ["3000", [30, 72, 150]],
    ],
    classes: [["Ocean", [43, 83, 112]]],
  },
};
rain.monthlyLegend = { ...rain.legend, title: "Regional precipitation", unit: "mm/month" };
const winter = {
  ...rain,
  styleId: "daena-atlas-precipitation-nh-winter",
  legend: rain.monthlyLegend,
  fixedMonth: 10,
  monthlyLegend: null,
};
const geology = {
  ...elevation,
  styleId: "daena-atlas-geology",
  terrainOnly: true,
  legend: { title: "Exposed material", unit: "", stops: [], classes: [["Shale", [100, 142, 134]]] },
};
const overlay = "00000000-0000-4000-8000-000000000002";
const switches = {
  ...imagery,
  layers: ["no-ice", "no-hillshade"].map((id) => ({ id, name: id, defaultVisible: false })),
};
const lit = terrainLayers(switches, []);
assert.ok(lit.every((row) => row.enabled));
assert.deepEqual(layerSelection(lit, [], true).activeLayerIds, []);
assert.deepEqual(layerSelection(toggleLayer(lit, "no-ice"), [], true).activeLayerIds, ["no-ice"]);
assert.equal(terrainLayers(switches, ["no-hillshade"])[1].enabled, false);
const initial = terrainLayers(imagery);
const mixed = toggleLayer(toggleLayer(initial, "streams"), "contours");
const off = terrainLayers(imagery, []);
for (const [rows, overlays, expected] of [
  [mixed, [overlay], ["contours", "rivers", overlay].sort()],
  [off, [], []],
  [off, [overlay], [overlay]],
]) {
  const selection = layerSelection(rows, overlays, true);
  assert.deepEqual(selection, { schemaVersion: 2, activeLayerIds: expected });
  const saved = JSON.parse(JSON.stringify(presetSelection(selection)));
  assert.equal(saved.layerSelectionVersion, 2);
  const restored = terrainLayers(imagery, saved.activeLayerIds);
  assert.deepEqual(restored, rows);
  assert.deepEqual(layerSelection(restored, overlays, true), selection);
}
assert.deepEqual(
  initial.filter((layer) => layer.enabled).map((layer) => layer.id),
  ["rivers", "streams"],
);
assert.equal(terrainLayers(elevation).filter((layer) => layer.enabled).length, 5);
assert.deepEqual(layerSelection([], [], false), { schemaVersion: 1, activeLayerIds: [] });
assert.deepEqual(presetSelection(layerSelection([], [], false)), { activeLayerIds: [] });
console.log("Atlas terrain selections round-trip with independent overlays and explicit empty layers");

// Exercise the mounted components and real OpenLayers visibility. Skip tile painting and native IPC.
const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/atlas-layers");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    minify: false,
    lib: {
      entry: resolve(root, "scripts/maps-atlas-entry.ts"),
      formats: ["es"],
      fileName: () => "atlas.js",
      cssFileName: "atlas",
    },
  },
});
const window = new Window();
const { document } = window;
await loadControlStyles(document, resolve(outDir, "atlas.css"), "dark");
Object.assign(globalThis, { window, document });
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: window.localStorage });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const {
  mount,
  unmount,
  tick,
  Studio,
  Panel,
  project,
  OlMap,
  mockIPC,
  DialogHost,
  saveDiscardDialog,
  MapEditor,
  DetachPhysicalLayerDialog,
  NativeVectorSession,
} = await import(pathToFileURL(resolve(outDir, "atlas.js")).href);
mockIPC(() => 1);
const maps = new Set();
OlMap.prototype.render = function () {
  maps.add(this);
};
OlMap.prototype.updateSize = function () {
  this.setSize([512, 384]);
};
const overlayLayer = { id: overlay, name: "Borders", role: "vector", defaultVisible: true };
// Capture each panel's poll callback, so stale-session races need no wall-clock sleeps.
const polls = [];
const interval = globalThis.setInterval;
globalThis.setInterval = (callback, ms, ...args) => {
  if (ms !== 2000) return interval(callback, ms, ...args);
  polls.push(callback);
  return undefined;
};
const opens = [];
const renders = [];
let readyExport;
let presets = [];
Object.assign(project, {
  atlasCapabilities: async () => ({
    supported: true,
    maxWidthPx: 8192,
    maxHeightPx: 4096,
    maxPixelCount: 33554432,
    timeModes: ["physical-offset-year"],
    styles: [imagery.styleId, elevation.styleId, rain.styleId, winter.styleId, geology.styleId],
    terrainStyles: [imagery, elevation, rain, winter, geology],
    layers: [overlayLayer],
    presets: presets.map(({ id, name }) => ({ id, name })),
  }),
  atlasStudioOpen: async (request) => {
    opens.push(request);
    return {
      ...request,
      labels: request.activeLayerIds.includes("labels")
        ? [{ id: "river:c7", text: "North Fork", point: [0, 0] }]
        : undefined,
      kind: "terrain",
      firstRiverZoom: request.mapEntityId === "dry" ? undefined : 5,
      emptyTerrainLayers:
        request.mapEntityId === "dry"
          ? ["rivers", "lakes", "sea-temperature", "ocean-currents", "coastlines"]
          : undefined,
      capturedContentGeneration: 1,
      sessionToken: crypto.randomUUID(),
      maxZoom: 12,
      tileSize: 256,
      tileUrlTemplate: "",
      vectorUrlTemplate: "",
    };
  },
  atlasStudioClose: async () => {},
  atlasStudioStatus: async () => ({}),
  listMapPins: async () => [],
  listFields: async () => [{ namespace: "maps", key: "atlasPresets", value: { presets } }],
  setField: async (field) => {
    presets = JSON.parse(JSON.stringify(field.value.presets));
  },
  atlasRenderBegin: async (mapEntityId, request, requestId) => {
    renders.push(request);
    readyExport = { mapEntityId, requestId, jobId: crypto.randomUUID(), kind: "export", state: "ready-to-save" };
    return readyExport;
  },
  atlasArtifactDiscard: async () => {},
  atlasJobCancel: async () => {},
});
const settle = async () => {
  await new Promise((done) => setTimeout(done, 0));
  await tick();
};
const attach = async (Component, props) => {
  const target = document.body.appendChild(document.createElement("div"));
  if (Component === Studio)
    props = { linkEdits: [], changeLocation: async () => assert.fail("unexpected location edit"), ...props };
  const component = mount(Component, { target, props });
  await settle();
  return { target, component };
};
for (const selectedFeatureCount of [0, 1]) {
  const dialog = await attach(DetachPhysicalLayerDialog, {
    sourceLayerName: "Rivers",
    epochOffsetYears: 0,
    selectedFeatureCount,
    totalSourceLayerFeatureCount: 3,
    initialScope: "layer",
    onconfirm: () => {},
    oncancel: () => {},
  });
  checkReviewActions(dialog.target, "Cancel", "Detach snapshot");
  if (selectedFeatureCount) {
    const choices = dialog.target.querySelectorAll('input[type="radio"]');
    assert.equal(choices.length, 2);
    assert.equal(document.activeElement, choices[0]);
    assert.equal(window.getComputedStyle(choices[0]).width, "16px");
    assert.equal(choices[1].checked, true);
  } else {
    assert.equal(document.activeElement.textContent.trim(), "Detach snapshot");
  }
  assert.equal(window.getComputedStyle(document.activeElement).outlineStyle, "solid");
  await unmount(dialog.component);
}
function checkExportField(target, label) {
  const field = target.querySelector(`[aria-label="${label}"]`);
  const reference = window.getComputedStyle(target.querySelector('[aria-label="Export format"]'));
  const style = window.getComputedStyle(field);
  assert.equal(style.borderRadius, "6px", label);
  for (const property of ["backgroundColor", "color", "height", "padding"]) {
    assert.equal(style[property], reference[property], `${label} ${property}`);
  }
}
const choose = async (select, id) => {
  select.value = id;
  select.dispatchEvent(new window.Event("change", { bubbles: true }));
  await settle();
};
const openStudio = async (mapId, layers = [overlayLayer], features = [], routeFeatures = []) => {
  let api;
  const view = await attach(Studio, {
    mapId,
    onready: (next) => {
      api = next;
    },
    overlayAuthoring: {
      layers,
      features,
      routeFeatures,
      setVisible: () => assert.fail("map changed"),
    },
  });
  view.target.querySelector("[id$='atlas-tab-layers']").click();
  await tick();
  return { ...view, api, map: [...maps].at(-1) };
};
const left = await openStudio("left");
const right = await openStudio("right");
assert.equal(maps.size, 2, "create only one map per pane");
let resumed = 0;
for (const view of [left, right]) {
  assert.equal(view.map.getTargetElement(), view.target.querySelector(".viewport"));
  assert.ok(view.target.querySelector(".map-busy"));
  for (const layer of view.map.getLayers().getArray().slice(8, 10)) {
    assert.equal(layer.getVisible(), false, "hidden flow layers stay out of the initial render");
  }
  view.map.renderSync = () => {
    resumed++;
    view.map.dispatchEvent("rendercomplete");
  };
}
document.dispatchEvent(new window.Event("visibilitychange"));
await tick();
document.dispatchEvent(new window.Event("visibilitychange"));
assert.equal(resumed, 2, "resume suspended first frames once without opening new sessions");
for (const view of [left, right]) {
  delete view.map.renderSync;
  assert.equal(view.target.querySelector(".map-busy"), null, "the first frame clears the busy state without refresh");
}
assert.equal(opens.length, 2);
const toggle = async (label) => {
  const button = left.target.querySelector('[aria-label="' + label + '"]');
  assert.ok(button, label);
  button.click();
  await tick();
};
assert.match(left.target.querySelector(".atlas-sidebar").textContent, /Zoom to 8 for streams/);
assert.ok(
  left.target.querySelector(
    '.style-field optgroup[label="How does climate vary?"] option[value="daena-atlas-precipitation"]',
  ),
);
const layerTab = left.target.querySelector("[id$='atlas-tab-layers']");
layerTab.focus();
layerTab.dispatchEvent(new window.KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }));
assert.equal(document.activeElement, left.target.querySelector("[id$='atlas-tab-places']"));
assert.equal(layerTab.getAttribute("aria-selected"), "true", "moving focus keeps an unfinished task active");
await toggle("Hide Atlas controls");
assert.ok(left.target.querySelector(".body.collapsed"));
assert.ok(!right.target.querySelector(".body.collapsed"));
assert.match(left.target.textContent, /Zoom to 5 for rivers/);
const fitMap = left.target.querySelector('[aria-label="Fit world"]');
const mapHost = left.target.querySelector(".viewport");
Object.defineProperties(mapHost, {
  clientWidth: { value: 320, configurable: true },
  clientHeight: { value: 160, configurable: true },
});
left.map.getView().setZoom(7);
left.map.getView().setCenter([2000000, 2000000]);
fitMap.click();
await tick();
assert.ok(
  Math.abs(256 * 2 ** left.map.getView().getZoom() - 160) < 0.01,
  "fit includes both polar limits on a short map",
);
assert.equal(left.map.getView().getMaxZoom(), 12);
assert.equal(left.api.exportView().projection, "equirectangular");
assert.ok(
  left.map
    .getView()
    .getCenter()
    .every((n) => Math.abs(n) < 1e-6),
);
delete mapHost.clientHeight;
delete mapHost.clientWidth;
fitMap.click();
await tick();
await toggle("Show Atlas controls");
await toggle("Hide streams");
await toggle("Show contours");
await toggle("Show wind");
await toggle("Show ocean-currents");
await toggle("Show ice-edge");
assert.equal(opens.length, 2);
assert.equal(left.api.exportView().seasonMonth, undefined);
const seasons = left.target.querySelector('[aria-label="Season"]');
assert.equal(seasons.options.length, 13);
assert.match(seasons.options[4].textContent, /90°/);
await choose(seasons, "4");
assert.equal(opens.at(-1).seasonMonth, 4);
assert.deepEqual(
  left.map
    .getLayers()
    .getArray()
    .slice(7, 10)
    .map((l) => l.getVisible()),
  [true, true, true],
);
assert.equal(right.api.exportView().seasonMonth, undefined);
await toggle("Hide ice-edge");
await toggle("Hide wind");
await toggle("Show sea-temperature");
await settle();
assert.ok(left.target.querySelector(".sea-scale"));
assert.ok(opens.at(-1).activeLayerIds.includes("sea-temperature"));
let finishStatus;
project.atlasStudioStatus = () => new Promise((resolve) => (finishStatus = resolve));
polls[0]();
const pendingStatus = finishStatus;
polls[0]();
assert.equal(finishStatus, pendingStatus, "overlapping polls can lose a label update");
left.api.refresh();
await settle();
finishStatus({ errorCode: "atlas.studio.stale" });
await settle();
assert.ok(!left.target.querySelector(".stale"), "late status cannot invalidate a newer session");
const epoch = left.target.querySelector('input[type="range"]');
const exactYear = left.target.querySelector('[aria-label="Years from epoch"]');
await choose(exactYear, "−8,003");
assert.equal(left.api.exportView().offsetYears, -8003);
epoch.dispatchEvent(new window.KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true, bubbles: true }));
await tick();
assert.equal(left.api.exportView().offsetYears, -7003);
await choose(exactYear, "100001");
assert.ok(left.target.querySelector('.epoch [role="alert"]'));
assert.equal(left.api.exportView().offsetYears, -7003);
await toggle("Reset to reference epoch");
assert.equal(left.api.exportView().offsetYears, 0);
epoch.dispatchEvent(new window.PointerEvent("pointerdown", { bubbles: true }));
epoch.value = "12340";
epoch.dispatchEvent(new window.Event("input", { bubbles: true }));
await tick();
assert.match(epoch.getAttribute("aria-valuetext"), /12,340 years after/);
assert.equal(left.api.exportView().offsetYears, 0);
epoch.dispatchEvent(new window.Event("change", { bubbles: true }));
assert.equal(left.api.exportView().offsetYears, 0, "early change during drag is still a preview");
window.dispatchEvent(new window.PointerEvent("pointerup", { bubbles: true }));
await tick();
assert.equal(left.api.exportView().offsetYears, 12340);
for (const how of ["Escape", "pointercancel"]) {
  epoch.dispatchEvent(new window.PointerEvent("pointerdown", { bubbles: true }));
  epoch.value = "-6000";
  epoch.dispatchEvent(new window.Event("input", { bubbles: true }));
  await tick();
  if (how === "Escape") {
    epoch.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    epoch.value = "-6050";
    epoch.dispatchEvent(new window.Event("input", { bubbles: true }));
    window.dispatchEvent(new window.PointerEvent("pointerup"));
  } else window.dispatchEvent(new window.PointerEvent("pointercancel"));
  await tick();
  assert.equal(left.api.exportView().offsetYears, 12340);
  assert.equal(epoch.value, "12340");
}
epoch.value = "-8000";
epoch.dispatchEvent(new window.Event("input", { bubbles: true }));
await tick();
assert.equal(left.api.exportView().offsetYears, -8000);
assert.equal(right.api.exportView().offsetYears, 0);
assert.deepEqual(right.api.exportView().activeLayerIds, [overlay, "rivers", "streams"]);
left.map.getView().setZoom(0.5);
assert.equal(left.api.exportView().projection, "equirectangular", "full longitude stays a world print");
left.map.getView().setZoom(10);
left.map.getView().setCenter([7.5 * 40_075_016.68557849, 0]);
const wrapped = left.api.exportView();
assert.ok(wrapped.extent.westLonMicro > 179_000_000 && wrapped.extent.westLonMicro <= 180_000_000);
assert.ok(wrapped.extent.eastLonMicro < -179_000_000 && wrapped.extent.eastLonMicro >= -180_000_000);
assert.equal(wrapped.heightPx, 1536);
left.map.setSize([192, 768]);
const narrow = await attach(Panel, { mapId: "left", seed: left.api.exportView() });
const fit = narrow.target.querySelector(".output-row select").options[0];
assert.equal(fit.disabled, false);
assert.equal(fit.selected, true);
assert.match(fit.textContent, /Fit .*102[34]×409[26]/);
await unmount(narrow.component);
left.map.setSize([512, 384]);
for (const expected of [[overlay, "contours", "ocean-currents", "rivers", "sea-temperature"], [overlay], []]) {
  if (expected.length === 1) {
    await toggle("Hide rivers");
    await toggle("Hide contours");
    await toggle("Hide ocean-currents");
    await toggle("Hide sea-temperature");
    await settle();
  } else if (!expected.length) {
    await toggle("Hide Borders");
  }
  left.map.getView().setZoom(0);
  assert.equal(left.api.exportView().projection, "equirectangular");
  assert.deepEqual(left.api.exportView().activeLayerIds, expected);
  left.map.getView().setZoom(10);
  // At high latitude, degree-based output dimensions would flatten the image.
  left.map.getView().setCenter([0, 8_400_000]);
  const seed = left.api.exportView();
  assert.equal(seed.projection, "web-mercator");
  assert.deepEqual(seed.activeLayerIds, expected);
  const panel = await attach(Panel, { mapId: "left", seed, onpresetssaved: left.api.updatePresets });
  assert.match(panel.target.textContent, /Regional\s+Imagery uses Studio terrain/);
  assert.doesNotMatch(panel.target.textContent, /Imagery prints in Elevation/);
  assert.equal(seed.heightPx, 1536);
  const sizes = panel.target.querySelector(".output-row select");
  assert.ok(sizes.options[2].disabled, "8K at 4:3 exceeds the height budget");
  await choose(sizes, "1");
  const click = async (text) => {
    [...panel.target.querySelectorAll("button")].find((el) => el.textContent.trim() === text).click();
    await settle();
  };
  await click("Save preset");
  const preset = presets.at(-1);
  assert.equal(preset.time.offsetYears, -8000);
  assert.equal(seed.seasonMonth, 4);
  assert.equal(preset.seasonMonth, 4);
  assert.equal(preset.layerSelectionVersion, 2);
  assert.deepEqual(preset.viewport.extent, seed.extent);
  assert.deepEqual(preset.activeLayerIds, expected);
  await click("Use legacy export layers");
  assert.match(panel.target.textContent, /Imagery prints in Elevation/);
  await choose(panel.target.querySelector('[aria-label="Export preset"]'), preset.id);
  assert.ok(panel.target.querySelector('[aria-label="Show streams"]'));
  await click("Render");
  assert.equal(renders.at(-1).seasonMonth, 4);
  assert.equal(renders.at(-1).widthPx, 4096);
  assert.equal(renders.at(-1).heightPx, 3072);
  assert.equal(renders.at(-1).projection, "web-mercator");
  assert.equal(renders.at(-1).schemaVersion, 2);
  assert.deepEqual(renders.at(-1).activeLayerIds, expected);
  const save = [...panel.target.querySelectorAll("button")].find((button) => button.textContent.trim() === "Save");
  assert.ok(!save.disabled);
  const exportSeason = panel.target.querySelector('[aria-label="Export season"]');
  checkExportField(panel.target, "Export season");
  checkExportField(panel.target, "Export preset");
  assert.equal(exportSeason.value, "4");
  await choose(exportSeason, "10");
  assert.ok(save.disabled);
  await choose(exportSeason, "4");
  assert.ok(!save.disabled);
  panel.target.querySelector('[aria-label="Show streams"]').click();
  await tick();
  assert.ok(save.disabled, "a changed selection cannot save the previous image");
  assert.match(panel.target.textContent, /Render again/);
  panel.target.querySelector('[aria-label="Hide streams"]').click();
  await tick();
  assert.ok(!save.disabled);
  await unmount(panel.component);
  const [style, presetChooser] = left.target.querySelectorAll(".style-field select");
  for (const menu of [style, presetChooser]) assert.equal(window.getComputedStyle(menu).height, "32px");
  const interpolates = () => left.map.getLayers().item(0).getSource().getInterpolate();
  assert.equal(interpolates(), true);
  await choose(style, rain.styleId);
  const seasonField = left.target.querySelector('[aria-label="Season"]');
  await choose(seasonField, "0");
  assert.equal(interpolates(), false);
  const key = () => left.target.querySelector('[aria-label="Map legend"]');
  assert.match(key().textContent, /mm\/orbit/);
  assert.match(key().textContent, /Ocean/);
  await choose(seasonField, "4");
  assert.match(key().textContent, /mm\/month/);
  const legacyButton = [...left.target.querySelectorAll("button")].find((b) =>
    b.textContent.includes("Use legacy layers"),
  );
  legacyButton.click();
  await tick();
  assert.equal(left.api.exportView().schemaVersion, 1);
  assert.ok(!left.target.querySelector('[aria-label="Season"]'));
  legacyButton.click();
  await tick();
  assert.equal(left.api.exportView().schemaVersion, 2);
  await choose(style, winter.styleId);
  assert.equal(left.target.querySelector('[aria-label="Season"]').disabled, true);
  assert.equal(left.api.exportView().seasonMonth, 10);
  await choose(style, elevation.styleId);
  assert.equal(left.target.querySelector('[aria-label="Season"]').disabled, false);
  assert.equal(left.api.exportView().styleId, elevation.styleId);
  await choose(presetChooser, preset.id);
  assert.equal(interpolates(), true);
  assert.equal(opens.at(-1).styleId, imagery.styleId);
  assert.equal(opens.at(-1).seasonMonth, 4);
  assert.deepEqual(opens.at(-1).activeLayerIds, expected);
  left.api.refresh();
  await settle();
  assert.deepEqual(left.api.exportView().activeLayerIds, expected);
  // OpenLayers draw order, from the base raster through the graticule.
  const visibility = left.map
    .getLayers()
    .getArray()
    .slice(0, 7)
    .map((layer) => layer.getVisible());
  assert.deepEqual(visibility, [
    true,
    expected.includes("contours"),
    false,
    false,
    false,
    expected.includes("rivers"),
    false,
  ]);
  assert.deepEqual(right.api.exportView().activeLayerIds, [overlay, "rivers", "streams"]);
  left.map.getView().setZoom(0);
  const worldSeed = left.api.exportView();
  worldSeed.activeLayerIds = [...worldSeed.activeLayerIds, "wind", "ice-edge"];
  const world = await attach(Panel, { mapId: "left", seed: worldSeed });
  assert.match(world.target.textContent, /World\s+Imagery uses Studio terrain/);
  await choose(world.target.querySelector('[aria-label="Export format"]'), "pdf");
  const render = [...world.target.querySelectorAll("button")].find((button) => button.textContent.trim() === "Render");
  render.click();
  await settle();
  assert.equal(renders.at(-1).projection, "equirectangular");
  assert.equal(renders.at(-1).seasonMonth, 4);
  assert.equal(renders.at(-1).format, "pdf");
  const savePdf = [...world.target.querySelectorAll("button")].find((button) => button.textContent.trim() === "Save");
  const pdfJob = readyExport;
  const saveAttempts = [];
  project.atlasArtifactSave = async (id) => {
    saveAttempts.push(id);
    return saveAttempts.length === 1 ? pdfJob : { ...pdfJob, state: "saved" };
  };
  savePdf.click();
  await settle();
  assert.equal(savePdf.disabled, false, "cancelling the picker keeps the rendered document available");
  assert.doesNotMatch(world.target.textContent, /Saved atlas PDF/);
  savePdf.click();
  await settle();
  assert.deepEqual(saveAttempts, [pdfJob.jobId, pdfJob.jobId]);
  assert.match(world.target.textContent, /Saved atlas PDF/);
  assert.equal(renders.at(-1).schemaVersion, 2);
  assert.deepEqual(renders.at(-1).activeLayerIds, [...new Set(worldSeed.activeLayerIds)].sort());
  const outputStyle = Array.from(world.target.querySelectorAll("select")).find((select) =>
    Array.from(select.options).some((option) => option.value === geology.styleId),
  );
  await choose(outputStyle, geology.styleId);
  assert.equal(render.disabled, false);
  assert.match(world.target.textContent, /World\s+Geology uses Studio terrain/);
  assert.doesNotMatch(world.target.textContent, /Use legacy export layers/);
  await choose(world.target.querySelector('[aria-label="Export preset"]'), preset.id);
  render.click();
  await settle();
  assert.equal(renders.at(-1).format, "png");
  assert.deepEqual(renders.at(-1).extent, seed.extent);
  assert.equal(renders.at(-1).projection, "web-mercator");
  assert.equal(renders.at(-1).heightPx, 3072);
  await choose(outputStyle, geology.styleId);
  assert.equal(render.disabled, false);
  await choose(world.target.querySelector('[aria-label="Years from epoch"]'), "-8003");
  await choose(world.target.querySelector('[aria-label="Export format"]'), "svg");
  render.click();
  await settle();
  assert.equal(renders.at(-1).styleId, geology.styleId);
  assert.equal(renders.at(-1).format, "svg");
  assert.equal(renders.at(-1).offsetYears, -8003);
  assert.equal(renders.at(-1).schemaVersion, 2);
  assert.equal(renders.at(-1).seasonMonth, 4);
  const projection = world.target.querySelector('[aria-label="Print view"]');
  await choose(projection, "region-equirectangular");
  render.click();
  await settle();
  assert.equal(renders.at(-1).projection, "equirectangular");
  assert.deepEqual(renders.at(-1).extent, seed.extent);
  assert.ok(renders.at(-1).heightPx < 3072);
  await choose(projection, "world-web-mercator");
  render.click();
  await settle();
  assert.equal(renders.at(-1).projection, "web-mercator");
  assert.equal(renders.at(-1).heightPx, renders.at(-1).widthPx);
  assert.equal(renders.at(-1).extent.westLonMicro, -180_000_000);
  await unmount(world.component);
}
// Legacy presets did not record terrain switches. Studio uses that style's defaults.
const legacy = { ...presets[0], id: crypto.randomUUID(), activeLayerIds: ["ocean", "relief"] };
delete legacy.layerSelectionVersion;
delete legacy.seasonMonth;
presets.push(legacy);
left.api.updatePresets(presets);
await tick();
await choose(left.target.querySelectorAll(".style-field select")[1], legacy.id);
assert.deepEqual(left.api.exportView().activeLayerIds, [overlay, "rivers", "streams"]);
assert.equal(left.api.exportView().seasonMonth, undefined);
await choose(right.target.querySelector('[aria-label="Season"]'), "10");
// Inspect a channel via the same Enter key path as the desktop map.
const worldWidth = 40_075_016.68557849;
right.map.getView().setCenter([worldWidth * 2, 0]);
right.map.getPixelFromCoordinate = ([x]) => {
  assert.ok(Math.abs(x - worldWidth * 2) < 1, "hit-test the visible world copy");
  return [200, 120];
};
right.map.getView().setZoom(10.85);
right.map.dispatchEvent("moveend");
const hitBefore = right.map.forEachFeatureAtPixel;
right.map.forEachFeatureAtPixel = (_pixel, read, options) => {
  const targets = right.map
    .getLayers()
    .getArray()
    .filter((l) => options.layerFilter(l));
  assert.equal(targets.length, 1);
  assert.equal(targets[0].getZIndex(), 4.5);
  return read({ get: (key) => ({ order: 3, accumulation: 64, source: "glacier-melt" })[key] });
};
const reading = {
  id: "river:c7",
  source: "lake-outlet",
  widthMm: 120000,
  meanDepthMm: 2300,
  speedMmS: 750,
  dischargeLS: 207000,
  bearingDeg: 90,
};
let inspectZoom;
project.atlasStudioInspect = async (_token, _lng, _lat, zoom) => {
  inspectZoom = zoom;
  return {
    hits: [{ kind: "physical-river", id: reading.id, label: "North Fork", layerId: "rivers", derived: false }],
    surface: {
      river: reading,
      geology: { material: "Volcanic rock", setting: "Volcanic arc" },
      surface: "land",
      climate: "forest",
      elevationMm: 20000,
      waterSurfaceMm: 0,
      windEastMilli: 3200,
      windNorthMilli: 0,
      terrainClimate: {
        thematic: { title: "Earthquake hazard", value: "23.75 % of scale", color: [200, 135, 43] },
        hazardPpm: [237500, 551100],
        landform: { slopePpm: 56000, reliefM: 390, localHigh: true },
        drainage: { basinSurface: null, closedBasin: true, runoffUmDay: 256, glacierMelt: true },
        season: {
          month: 10,
          durationMilliDays: 22500,
          temperatureCentiC: -150,
          landSnowPpm: 400000,
          landPrecipitationMm: 24,
        },
        warmestMonthCentiC: 2750,
        coldestMonthCentiC: -350,
        elevationAdjustmentCentiC: -180,
        petMm: 1400,
      },
      seasonalRangeCentiC: 3100,
      freeze: "seasonal",
      biomeReason: "Annual climate",
      temperatureCentiC: 1200,
      precipitationMm: 700,
    },
  };
};
right.target.querySelector("[id$='atlas-tab-inspect']").click();
await tick();
right.target
  .querySelector("[id$='atlas-studio-map']")
  .dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter" }));
await settle();
assert.equal(inspectZoom, 11);
const place = right.target.querySelector("[id$='atlas-pane-inspect'] .place");
for (const value of ["120 m", "2.3 m", "0.75 m/s", "207 m³/s", "90° from north", "Volcanic rock", "Volcanic arc"]) {
  assert.ok(place.textContent.includes(value), value);
}
for (const value of [
  "Order 3 · weight 64",
  "Unavailable for small streams",
  "5.60%",
  "390 m · local summit",
  "23.75 % of scale",
  "Closed basin",
  "0.256 mm/day",
  "Includes glacier melt",
  "Lake outlet",
  "22.5 days",
  "24 mm/month",
  "3.2 m/s toward 90°",
  "-1.5 °C",
  "27.5 °C",
  "-3.5 °C",
  "-1.8 °C",
  "700 mm/orbit",
  "1,400 mm/orbit",
  "0.50",
]) {
  assert.ok(place.textContent.includes(value), value);
}
right.map.getView().setZoom(12);
right.map.dispatchEvent("moveend");
await settle();
assert.equal(inspectZoom, 12);
const streamHit = right.map.forEachFeatureAtPixel;
right.map.forEachFeatureAtPixel = () => undefined;
right.map.dispatchEvent("rendercomplete");
await tick();
assert.doesNotMatch(place.textContent, /Order 3/);
right.map.forEachFeatureAtPixel = streamHit;
right.map.dispatchEvent("rendercomplete");
await tick();
assert.match(place.textContent, /Order 3/);
right.map.forEachFeatureAtPixel = hitBefore;
assert.equal(place.querySelector(".flow-arrow").style.transform, "rotate(90deg)");
assert.ok(right.target.textContent.includes("Name North Fork"));
Array.from(right.target.querySelectorAll(".pick-overlay button"))
  .find((button) => button.textContent === "Place details")
  .click();
await tick();
const details = right.target.querySelector(".place-sheet");
for (const value of ["Month 10", "Regional snow", "Warmest month", "-3.5 °C", "31.0 °C", "Seasonal", "0.50"]) {
  assert.ok(details.textContent.includes(value), value);
}
assert.ok(details.textContent.includes("Closed basin"));
assert.ok(details.textContent.includes("Volcanic hazard"));
assert.ok(!details.textContent.includes("solstice"));
assert.equal(details.querySelector('[aria-label="Wind"]'), null);
assert.equal(details.textContent.includes("Storm suitability"), false);
right.target.querySelector('[aria-controls="place-guide-list"]').click();
await tick();
assert.ok(right.target.querySelector("#place-guide-list").textContent.includes("potential evapotranspiration"));
right.target.querySelector('[aria-label="Close place details"]').click();
await tick();
right.target.querySelector("[id$='atlas-tab-layers']").click();
await tick();
right.target.querySelector('[aria-label="Hide rivers"]').click();
await tick();
right.target.querySelector("[id$='atlas-tab-inspect']").click();
await tick();
assert.equal(right.target.querySelector(".flow-arrow"), null);
assert.ok(!right.target.textContent.includes("North Fork"));
assert.ok(right.target.textContent.includes("Volcanic arc"));
const inland = await project.atlasStudioInspect();
for (const [basinSurface, label] of [
  ["overflowing-lake", "Overflowing lake"],
  ["closed-lake", "Closed saline lake"],
  ["salt-flat", "Dry salt flat"],
]) {
  const dry = basinSurface === "salt-flat";
  project.atlasStudioInspect = async () => ({
    hits: [],
    surface: {
      ...inland.surface,
      river: undefined,
      surface: dry ? "land" : "lake",
      terrainClimate: {
        ...inland.surface.terrainClimate,
        drainage: { basinSurface, closedBasin: true, runoffUmDay: dry ? 0 : null, glacierMelt: false },
      },
    },
  });
  right.target
    .querySelector("[id$='atlas-studio-map']")
    .dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter" }));
  await settle();
  const summary = right.target.querySelector("[id$='atlas-pane-inspect'] .place").textContent;
  assert.ok(summary.includes(label));
  assert.ok(summary.includes("Closed basin"));
  assert.equal(summary.includes("Mean runoff"), dry);
}
project.atlasStudioInspect = async () => ({
  hits: [],
  surface: {
    ...inland.surface,
    river: undefined,
    geology: undefined,
    surface: "ice",
    elevationMm: -2050000,
    terrainClimate: {
      ...inland.surface.terrainClimate,
      drainage: undefined,
      marine: { depthMm: 2050000, temperatureCentiC: -180, currentUmS: [-130000, 0], setting: "Subduction margin" },
      season: {
        month: 10,
        durationMilliDays: 32500,
        temperatureCentiC: -2230,
        seaIcePpm: 815000,
        seaIceThicknessMm: 1560,
      },
    },
  },
});
right.target
  .querySelector("[id$='atlas-studio-map']")
  .dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter" }));
await settle();
const marine = right.target.querySelector("[id$='atlas-pane-inspect'] .place");
for (const value of [
  "2050 m below water",
  "1.56 m",
  "82%",
  "-22.3 °C",
  "-1.8 °C",
  "0.130 m/s toward 270°",
  "Subduction margin",
]) {
  assert.ok(marine.textContent.includes(value), marine.textContent);
}
assert.ok(!marine.textContent.includes("Mean runoff"));
assert.ok(!marine.textContent.includes("Regional snow"));
// Keep the pinned site and re-read it through the new session token.
const winterSample = await project.atlasStudioInspect();
const samples = [];
project.atlasStudioInspect = async (token, lng, lat) => {
  samples.push({ token, lng, lat });
  return {
    hits: [],
    surface: {
      ...winterSample.surface,
      surface: "ocean",
      terrainClimate: {
        ...winterSample.surface.terrainClimate,
        marine: { ...winterSample.surface.terrainClimate.marine, currentUmS: samples.length === 1 ? [700, 700] : null },
        season: {
          ...winterSample.surface.terrainClimate.season,
          month: 4,
          temperatureCentiC: 620,
          seaIcePpm: 0,
          seaIceThicknessMm: 0,
        },
      },
    },
  };
};
const rightSeason = right.target.querySelector('[aria-label="Season"]');
await choose(rightSeason, "4");
assert.ok(marine.textContent.includes("6.2 °C"));
assert.ok(marine.textContent.includes("Below 0.001 m/s"));
assert.ok(!marine.textContent.includes("1.56 m"));
assert.ok(right.target.querySelector(".pick-overlay"));
await choose(rightSeason, "5");
assert.equal(samples.length, 2);
assert.ok(marine.textContent.includes("Unresolved"));
assert.notEqual(samples[0].token, samples[1].token);
assert.equal(samples[0].lng, samples[1].lng);
assert.equal(samples[0].lat, samples[1].lat);
// Keep the key tied to the same selected site when changing season and style on sea ice.
right.target.querySelector("[id$='atlas-tab-layers']").click();
await settle();
project.atlasStudioInspect = async () => ({
  hits: [],
  surface: {
    ...winterSample.surface,
    terrainClimate: {
      ...winterSample.surface.terrainClimate,
      thematic: { title: "Regional precipitation", value: "17 mm/month", color: [45, 60, 99] },
    },
  },
});
await choose(right.target.querySelector(".style-field select"), rain.styleId);
assert.ok(!right.target.querySelector(".key-reading"), "old readings cannot appear under a newly chosen style");
await choose(rightSeason, "10");
assert.match(right.target.querySelector(".key-reading").textContent, /Selected.*17 mm\/month/);
assert.ok(right.target.querySelector(".spot-marker"));
assert.match(right.target.querySelector(".view-summary").textContent, /Precipitation.*Month 10/);
await unmount(left.component);
await unmount(right.component);
// Absence applies to the epoch, while zoom advice only depends on scale.
{
  const { map, component, target, api } = await openStudio("dry");
  map.dispatchEvent("rendercomplete");
  await settle();
  assert.match(target.textContent, /No ocean at this epoch/);
  assert.match(target.textContent, /No mapped rivers at this epoch/);
  assert.doesNotMatch(target.textContent, /Minor tributaries/);
  map.getView().setZoom(8);
  map.dispatchEvent("moveend");
  await tick();
  assert.doesNotMatch(target.textContent, /Zoom to 8 for streams/);
  const tab = async (id) => {
    target.querySelector("[id$='atlas-tab-" + id + "']").click();
    await settle();
  };
  const button = async (label) => {
    const b = [...target.querySelectorAll(".find-place button")].find((el) => el.textContent.trim() === label);
    assert.ok(b && !b.disabled, label);
    b.click();
    await settle();
  };
  await tab("places");
  assert.ok(target.querySelector(".sidebar-head").hidden);
  await button("Coastal");
  const query = target.querySelector(".criteria");
  assert.match(query.textContent, /coast ≤50 km/);
  project.physicalFindPlace = async (id, epoch, q) => {
    assert.equal(q.coastDistanceKmMax, 50);
    return { candidates: [], candidateCount: 0, matchedCells: 0 };
  };
  await button("Search");
  assert.match(target.textContent, /No region matches/);
  await tab("layers");
  await tab("places");
  assert.match(query.textContent, /coast ≤50 km/);
  await button("Clear");
  const coastMin = [...target.querySelectorAll(".detail-grid label")]
    .find((label) => label.textContent.includes("Coast min km"))
    .querySelector("input");
  coastMin.value = "0";
  coastMin.dispatchEvent(new window.Event("input", { bubbles: true }));
  await tick();
  assert.match(query.textContent, /coast 0–50 km/);
  assert.equal(
    target.querySelector('.chips[aria-label="Water"] button.active')?.textContent.trim(),
    "Custom",
    "zero is an explicit lower bound",
  );
  const min = target.querySelector(".detail-grid input");
  min.value = "-50";
  min.dispatchEvent(new window.Event("input", { bubbles: true }));
  const late = Promise.withResolvers();
  let submitted;
  project.physicalFindPlace = async (_id, _epoch, q) => {
    submitted = q;
    return late.promise;
  };
  await button("Search");
  assert.equal(submitted.altitudeMMin, -50);
  await tab("layers");
  await choose(target.querySelector('[aria-label="Years from epoch"]'), "+17");
  late.resolve({ candidateCount: 0, candidates: [], matchedCells: 0 });
  await settle();
  assert.equal(api.exportView().offsetYears, 17);
  assert.doesNotMatch(target.textContent, /No region matches/);
  await unmount(component);
}
// Calendar years are resolved by the project, including negative offsets.
{
  const capabilities = project.atlasCapabilities,
    open = project.atlasStudioOpen;
  project.atlasCapabilities = async () => ({
    ...(await capabilities()),
    timeModes: ["physical-offset-year", "calendar-year"],
    calendarBinding: { calendarReferenceYear: 700 },
  });
  project.atlasStudioOpen = async (request) => ({
    ...(await open(request)),
    offsetYears: request.timeKind === "calendar-year" ? request.authoredYear - 700 : request.offsetYears,
  });
  const { target, api, component, map } = await openStudio("calendar");
  const mode = target.querySelector(".time-row select");
  await choose(mode, "calendar-year");
  assert.ok(!target.querySelector(".epoch"), "calendar hides physical slider");
  const year = target.querySelector(".time-row input");
  year.value = "283";
  year.dispatchEvent(new window.Event("input", { bubbles: true }));
  await tick();
  await choose(target.querySelector('[aria-label="Season"]'), "4");
  map.dispatchEvent("rendercomplete");
  await settle();
  assert.equal(api.exportView().offsetYears, -417);
  assert.equal(api.exportView().authoredYear, 283);
  assert.match(target.querySelector(".view-summary").textContent, /Year 283/);
  const panel = await attach(Panel, { mapId: "calendar", seed: api.exportView() });
  const time = panel.target.querySelector('[aria-label="Time mode"]');
  checkExportField(panel.target, "Time mode");
  checkExportField(panel.target, "Authored year");
  assert.ok(!panel.target.querySelector(".epoch"));
  await choose(time, "physical-offset-year");
  assert.equal(panel.target.querySelector(".epoch .year").value, "-417");
  await choose(time, "calendar-year");
  assert.ok(!panel.target.querySelector(".epoch"));
  const render = [...panel.target.querySelectorAll("button")].find((b) => b.textContent.trim() === "Render");
  render.click();
  await settle();
  assert.equal(renders.at(-1).timeKind, "calendar-year");
  assert.equal(renders.at(-1).authoredYear, 283);
  await unmount(panel.component);
  await choose(mode, "physical-offset-year");
  await choose(target.querySelector('[aria-label="Season"]'), "0");
  assert.equal(target.querySelector(".epoch .year").value, "-417");
  assert.equal(api.exportView().authoredYear, null);
  // The map can resize before the host ResizeObserver. Simulate the spot
  // actions docking beneath a selection close to the bottom edge.
  map.getPixelFromCoordinate = () => [256, 374];
  map.getView().setCenter([0, 0]);
  map.dispatchEvent({ type: "singleclick", coordinate: [0, -182 * map.getView().getResolution()], pixel: [256, 374] });
  await settle();
  map.setSize([512, 256]);
  assert.ok(map.getView().getCenter()[1] < 0, "dock keeps the selected spot above the panel");
  await unmount(component);
  project.atlasCapabilities = capabilities;
  project.atlasStudioOpen = open;
}
// A feature inserted later (or reinserted during an edit) cannot cover a higher layer.
const top = { ...overlayLayer, order: 15, opacity: 0.5, style: { fillOpacity: 0.5 } };
const bottom = { ...overlayLayer, id: crypto.randomUUID(), order: 1, style: {} };
const polygon = (layer) => ({
  type: "Feature",
  id: crypto.randomUUID(),
  properties: { daena: { layerId: layer.id } },
  geometry: {
    type: "Polygon",
    coordinates: [
      [
        [0, 0],
        [5, 0],
        [5, 5],
        [0, 5],
        [0, 0],
      ],
    ],
  },
});
const point = { ...polygon(top), geometry: { type: "Point", coordinates: [2, 3] } };
const line = {
  ...polygon(bottom),
  geometry: {
    type: "LineString",
    coordinates: [
      [179, 2],
      [-179, 5],
    ],
  },
};
line.properties.daena.name = "East road";
imagery.layers.push(
  ...["no-ice", "no-hillshade", "labels"].map((id) => ({ id, name: id, role: id, defaultVisible: false })),
);
const polygons = [polygon(top), polygon(bottom), point, line];
const stacked = await openStudio("stacked", [top, bottom], polygons, [line]);
const authored = stacked.map
  .getLayers()
  .getArray()
  .find((layer) => layer.getZIndex() === 10);
const styleFor = (id) => authored.getStyleFunction()(authored.getSource().getFeatureById(id), 1);
assert.ok(authored.getSource().getFeatureById(point.id));
const [west, , east] = authored.getSource().getFeatureById(line.id).getGeometry().getExtent();
assert.ok(east - west < 300000, "a short route must cross the date line without spanning the map");
assert.equal(line.geometry.coordinates[1][0], -179);
assert.equal(
  stacked.map
    .getLayers()
    .getArray()
    .find((layer) => layer.getZIndex() === 15)
    .getSource()
    .getFeatures().length,
  0,
);
assert.ok(styleFor(point.id).getImage());
assert.ok(styleFor(polygons[0].id).getZIndex() > styleFor(polygons[1].id).getZIndex());
const toggleStacked = async (label) => {
  stacked.target.querySelector('[aria-label="' + label + '"]').click();
  await settle();
};
await toggleStacked("Hide no-hillshade");
assert.ok(stacked.api.exportView().activeLayerIds.includes("no-hillshade"));
assert.deepEqual(stacked.api.capture().settings.terrainIds, ["no-hillshade", "rivers", "streams"]);
const delayedPins = Promise.withResolvers();
project.listMapPins = () => delayedPins.promise;
await toggleStacked("Show labels");
const names = stacked.map
  .getLayers()
  .getArray()
  .find((layer) => layer.getZIndex() === 21)
  .getSource();
assert.equal(names.getFeatures().length, 1);
assert.equal(names.getFeatures()[0].get("label"), "North Fork");
const [pathStyle, nameStyle] = styleFor(line.id);
assert.ok(pathStyle.getStroke());
assert.equal(nameStyle.getText().getText(), "East road");
assert.deepEqual(
  nameStyle.getGeometry().getCoordinates(),
  authored.getSource().getFeatureById(line.id).getGeometry().getFirstCoordinate(),
);
await toggleStacked("Hide labels");
assert.equal(names.getFeatures().length, 0);
delayedPins.resolve([]);
await settle();
assert.equal(names.getFeatures().length, 0);
assert.equal(styleFor(line.id).getText(), null);
await unmount(stacked.component);

// A newly created world starts at the Mapper selection, even near the projection limit.
let inspected;
project.atlasStudioInspect = async (_token, lng, lat) => {
  inspected = [lng, lat];
  return winterSample;
};
const fromMapper = await attach(Studio, {
  mapId: "created",
  takePreviewLocation: (id) => {
    assert.equal(id, "created");
    return [-63.218, 87.25];
  },
});
const createdMap = [...maps].at(-1);
createdMap.getPixelFromCoordinate = () => [256, 50];
createdMap.dispatchEvent("postrender");
await settle();
assert.deepEqual(inspected, [-63218000, 87250000]);
assert.equal(createdMap.getView().getZoom(), 4);
assert(createdMap.getView().getCenter()[1] < 20_040_000);
assert.match(fromMapper.target.querySelector(".pick-overlay").textContent, /-63.2180°, 87.2500°/);
await unmount(fromMapper.component);
// A single drawn feature stays one region on either repeated copy of the world.
for (const offset of [-360, 0, 360]) {
  const ring = [
    [170, -10],
    [190, -10],
    [190, 10],
    [170, 10],
    [170, -10],
  ];
  const region = drawnRegion({ type: "Polygon", coordinates: [ring.map(([x, y]) => [x + offset, y])] });
  assert.deepEqual(region, {
    type: "MultiPolygon",
    coordinates: [
      [
        [
          [170, -10],
          [180, -10],
          [180, 10],
          [170, 10],
          [170, -10],
        ],
      ],
      [
        [
          [-180, -10],
          [-170, -10],
          [-170, 10],
          [-180, 10],
          [-180, -10],
        ],
      ],
    ],
  });
}
// Exercise the real Studio toolbar, draw interaction, keyboard scope and shared desktop dialog.
{
  const dialogs = await attach(DialogHost, {});
  const dialogClick = async (selector) => {
    await settle();
    dialogs.target.querySelector(selector).click();
    await settle();
  };
  for (const [selector, expected] of [
    [".discard", "discard"],
    [".dialog-cancel:not(.discard)", null],
    [".dialog-confirm", "save"],
  ]) {
    const choice = saveDiscardDialog("Leave?", "Unsaved map");
    await dialogClick(selector);
    assert.equal(await choice, expected);
  }
  const edits = [];
  let saved = false;
  let drawn;
  const region = polygon(top);
  region.properties.daena.name = "East Reach";
  const layer = { ...top, style: { fill: "#558855", stroke: "#884422", fillOpacity: 0.45 } };
  let api;
  const { target, component } = await attach(Studio, {
    mapId: "edit",
    mapName: "West Reach",
    onready: (next) => (api = next),
    overlayAuthoring: {
      layers: [layer, bottom],
      features: [region],
      routeFeatures: [],
      activeLayerId: layer.id,
      dirty: true,
      canUndo: true,
      canRedo: true,
      save: async () => {
        edits.push("save");
        return saved;
      },
      undo: () => edits.push("undo"),
      redo: () => edits.push("redo"),
      addFeature: (f) => {
        drawn = f;
        edits.push(f.geometry.type);
      },
      setVisible: () => assert.fail("temporary visibility edited the map"),
    },
  });
  const map = [...maps].at(-1);
  map.getPixelFromCoordinate = (coordinate) => coordinate;
  map.dispatchEvent("rendercomplete");
  const draw = () =>
    map
      .getInteractions()
      .getArray()
      .find((i) => i.finishDrawing);
  const click = async (text) => {
    const button = [...target.querySelectorAll("button")].find((b) => b.textContent.trim() === text);
    assert.ok(button, text);
    button.click();
    await settle();
  };
  const key = (node, key, shiftKey = false) =>
    node.dispatchEvent(
      new window.KeyboardEvent("keydown", {
        key,
        ctrlKey: true,
        shiftKey,
        bubbles: true,
        cancelable: true,
      }),
    );
  const view = target.querySelector(".viewport");
  assert.match(target.querySelector(".edit-bar").textContent, /West Reach.*Unsaved changes/s);
  await click("Draw");
  await click("Polygon");
  assert.ok(draw());
  await click("Inspect");
  assert.equal(draw(), undefined);
  await click("Draw");
  await click("Polygon");
  draw().appendCoordinates([
    [0, 0],
    [1000, 1000],
    [2000, 0],
  ]);
  assert.equal(api.pendingTask(), "unfinished shape");
  await click("Inspect");
  await dialogClick(".dialog-cancel");
  assert.ok(draw());
  assert.deepEqual(edits, []);
  draw().finishDrawing();
  await settle();
  assert.deepEqual(edits, ["Polygon"]);
  await click("Polygon");
  draw().appendCoordinates([
    [0, 0],
    [1000, 1000],
  ]);
  await click("Layers");
  await dialogClick(".dialog-confirm");
  assert.equal(draw(), undefined);
  assert.equal(api.pendingTask(), null);
  await click("Draw");
  const field = target.querySelector(".region-name");
  key(field, "z");
  field.focus();
  await settle();
  await click("Place");
  await dialogClick(".dialog-confirm");
  assert.equal(target.querySelector(".map-link-panel"), null);
  assert.match(target.textContent, /Resolve the save problem/);
  await click("Inspect");
  key(view, "z");
  key(view, "z", true);
  await click("Save map");
  assert.deepEqual(edits, ["Polygon", "save", "undo", "redo", "save"]);
  await click("Routes");
  await click("Pick start and end");
  map.dispatchEvent({ type: "singleclick", coordinate: [0, 0], pixel: [1, 1] });
  await settle();
  assert.equal(api.pendingTask(), "route start");
  assert.match(target.querySelector(".endpoints").textContent, /0.000°, 0.000°/);
  assert.ok(target.querySelector(".route-centre"));
  target.querySelector(".toggle-controls").click();
  await settle();
  assert.equal(api.pendingTask(), "route start");
  assert.match(target.querySelector(".pick-arming").textContent, /end on land/);
  assert.ok(target.querySelector(".body.collapsed"));
  await click("Routes");
  assert.equal(api.pendingTask(), "route start");
  assert.ok(!target.querySelector(".body.collapsed"));
  await click("Layers");
  await dialogClick(".dialog-confirm");
  assert.equal(api.pendingTask(), null);
  await click("Routes");
  project.physicalSuggestRoutes = async () => ({ suggestionCount: 0, suggestions: [] });
  await click("Pick start and end");
  map.dispatchEvent({ type: "singleclick", coordinate: [0, 0], pixel: [1, 1] });
  map.dispatchEvent({ type: "singleclick", coordinate: [1000000, 0], pixel: [5, 1] });
  await settle();
  assert.match(target.textContent, /No land path/);
  assert.match(target.querySelector(".endpoints").textContent, /8.983°/);
  project.physicalSuggestRoutes = async () => ({
    suggestionCount: 1,
    suggestions: [
      {
        id: 1,
        label: "Pass",
        lengthM: 10200,
        climbM: 500,
        tradeoff: "Short",
        reasons: ["Short", "Steep"],
        coordinates: [
          [
            [0, 0],
            [8900000, 100000],
          ],
        ],
      },
    ],
  });
  await click("Pick start and end");
  view.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter" }));
  map.dispatchEvent({ type: "singleclick", coordinate: [1000000, 0], pixel: [5, 1] });
  await settle();
  assert.match(target.querySelector(".endpoints").textContent, /8.900°, 0.100°/);
  assert.match(target.querySelector(".route-results").textContent, /Accept as road.*Route details/s);
  assert.deepEqual(edits, ["Polygon", "save", "undo", "redo", "save"]);
  await click("Places");
  await click("Low-hazard coast");
  const coast = {
    id: 1,
    latitudeMicrodegrees: 1500000,
    longitudeMicrodegrees: 1000000,
    areaKm2: 700,
    means: { biomeClass: 3, temperatureCentiC: 1000, precipitationMm: 500, altitudeM: 12 },
    risks: [],
    reasons: ["Near coast"],
    preferences: [],
  };
  project.physicalFindPlace = async () => ({ candidateCount: 1, matchedCells: 12, candidates: [coast] });
  await click("Search");
  map.dispatchEvent("postrender");
  await settle();
  assert.match(target.querySelector(".criteria").textContent, /coast ≤30 km/);
  assert.match(target.querySelector(".find-results").textContent, /Near coast.*Pin/s);
  assert.match(target.querySelector(".pick-overlay").textContent, /1.0000°, 1.5000°/);
  assert.deepEqual(edits, ["Polygon", "save", "undo", "redo", "save"]);
  const land = Promise.withResolvers();
  project.atlasStudioProposeRegion = () => land.promise;
  await click("Draw");
  await click("Landmass");
  map.dispatchEvent({ type: "singleclick", coordinate: [0, 0], pixel: [1, 1] });
  await settle();
  assert.equal(api.pendingTask(), "landmass selection");
  await click("Inspect");
  await dialogClick(".dialog-confirm");
  land.reject(new Error("late landmass selection"));
  await settle();
  assert.doesNotMatch(target.textContent, /late landmass/);
  assert.equal(api.pendingTask(), null);
  project.queryEntities = async () => ({ items: [] });
  project.listModuleManifests = async () => [];
  map.dispatchEvent({ type: "singleclick", coordinate: [0, 0], pixel: [1, 1] });
  await settle();
  await click("Link to entity");
  await click("Use map click");
  await click("Draw");
  await dialogClick(".dialog-cancel");
  assert.equal(api.pendingTask(), "location link draft");
  await click("Draw");
  await dialogClick(".dialog-confirm");
  assert.equal(api.pendingTask(), null);
  await click("Layers");
  target.querySelector('[aria-label="Hide Borders"]').click();
  await settle();
  await click("Draw");
  assert.match(target.textContent, /hidden in this view/);
  await click("Show layer");
  assert.ok(api.exportView().activeLayerIds.includes(layer.id));
  await click("Polygon");
  draw().appendCoordinates(
    [
      [-100, 0],
      [100, 0],
      [100, 10],
    ].map((point) => fromLonLat(point)),
  );
  draw().finishDrawing();
  await settle();
  assert.match(target.textContent, /Region not added.*180°/);
  assert.ok(draw(), "the author can immediately redraw");
  draw().appendCoordinates(
    [
      [170, -10],
      [190, -10],
      [190, 10],
      [170, 10],
    ].map((point) => fromLonLat(point)),
  );
  draw().finishDrawing();
  await settle();
  assert.equal(drawn.geometry.type, "MultiPolygon");
  assert.equal(drawn.geometry.coordinates.length, 2);
  assert.doesNotMatch(target.textContent, /Region not added/);
  saved = true;
  target.querySelector(".region-name").focus();
  await settle();
  project.listMapPins = async () => [
    {
      id: "pin",
      entityId: "place",
      role: "region",
      label: "East Reach",
      anchor: {
        kind: "provider-feature",
        provider: "daena-physical",
        featureKind: "geojson-feature",
        featureId: region.id,
      },
    },
  ];
  await click("Place");
  await dialogClick(".dialog-confirm");
  const panel = target.querySelector(".map-link-panel");
  assert.equal(panel.querySelector("header strong").textContent.trim(), "East Reach");
  assert.match(panel.querySelector(".existing-links").textContent, /East Reach/);
  const role = panel.querySelector(".target input");
  assert.equal(role.value, "region");
  assert.equal(api.pendingTask(), null, "reading a saved link has no pending work");
  role.value = "province";
  role.dispatchEvent(new window.Event("input", { bubbles: true }));
  await settle();
  assert.equal(api.pendingTask(), "location link draft");
  role.value = "region";
  role.dispatchEvent(new window.Event("input", { bubbles: true }));
  await settle();
  assert.equal(api.pendingTask(), null);
  await click("Inspect");
  assert.equal(target.querySelector(".map-link-panel"), null);
  await unmount(component);
  await unmount(dialogs.component);
}
// Exercise the actual editor boundary with local session data and no tile server.
{
  const capabilities = project.atlasCapabilities;
  const open = project.atlasStudioOpen;
  const mapId = "navigation";
  const layer = { ...overlayLayer, kind: "vector", overlayFamily: "political" };
  const landLayer = { id: "land", name: "Land", kind: "vector", order: -1, locked: true, defaultVisible: true };
  const continent = polygon(landLayer);
  const collection = (features) => JSON.stringify({ type: "FeatureCollection", features });
  const pins = [
    { id: "polar", anchor: { kind: "point", point: [0.999, 0.01] } },
    {
      id: "place",
      anchor: { kind: "provider-feature", featureKind: "geojson-feature", featureId: point.id, fallbackPoint: [0, 0] },
    },
    {
      id: "lost",
      resolution: "unresolved",
      anchor: { kind: "provider-feature", featureKind: "geojson-feature", featureId: "gone", fallbackPoint: [0, 0] },
    },
  ];
  Object.assign(project, {
    atlasCapabilities: async () => ({ ...(await capabilities()), supportsStudio: true }),
    listFields: async () => [
      { namespace: "maps", key: "map", value: { provider: { id: "daena-physical" }, authoredSourceAssetId: "source" } },
      { namespace: "maps", key: "layers", value: { layers: [layer, landLayer] } },
    ],
    listAssets: async () => [{ id: "source" }],
    readAssetBytes: async () => new TextEncoder().encode(collection([point])),
    physicalMapDerivedEpoch: async () => ({ geojson: collection([continent]), epochOffsetYears: 0 }),
    listMapPins: async () => pins,
  });
  const mountEditor = async (props = {}) => {
    const session = new NativeVectorSession();
    const view = await attach(MapEditor, { mapId, session, ...props });
    await settle();
    return { ...view, session };
  };
  const render = async () => {
    const map = [...maps].at(-1);
    map.getPixelFromCoordinate = () => [250, 100];
    map.dispatchEvent("postrender");
    map.dispatchEvent("rendercomplete");
    await settle();
    return map;
  };
  const click = async (target, label) => {
    const button = [...target.querySelectorAll("button")].find(
      (b) => b.textContent.trim() === label || b.getAttribute("aria-label") === label,
    );
    assert.ok(button && !button.disabled, label + " unavailable " + target.textContent.slice(0, 260));
    button.click();
    await settle();
  };
  const frame = () => new Promise((done) => window.requestAnimationFrame(done));
  {
    const saved = { ...project };
    const lighthouse = {
      ...point,
      properties: { daena: { ...point.properties.daena, layerId: layer.id, name: "Lighthouse", custom: {} } },
    };
    const descriptor = {
      schemaVersion: 1,
      provider: { id: "daena-openlayers" },
      coordinateSpace: {
        kind: "world",
        extent: [-180, -90, 180, 90],
        origin: "bottom-left",
        units: { id: "world-unit", label: "World units", metresPerUnit: null },
      },
      sourceAssetId: "source",
      backgrounds: [],
    };
    project.atlasCapabilities = async () => ({ supportsStudio: false, supported: false });
    project.listFields = async (id) =>
      id === "stone"
        ? []
        : [
            { namespace: "maps", key: "map", value: descriptor },
            { namespace: "maps", key: "layers", value: { layers: [layer] } },
          ];
    project.listMapPins = async () => [];
    project.readAssetBytes = async () => new TextEncoder().encode(collection([lighthouse]));
    project.queryEntities = async () => ({ items: [{ id: "stone", name: "Stonebridge" }] });
    project.listModuleManifests = async () => [];
    const view = await mountEditor({ focusFeatureId: lighthouse.id });
    await settle();
    const input = async (el, value) => {
      el.value = value;
      el.dispatchEvent(new window.Event("input", { bubbles: true }));
      await settle();
    };
    const field = (label) => view.target.querySelector('[aria-label="' + label + '"]');
    const press = (label) => click(view.target, label);
    assert.equal(field("Feature name")?.value, "Lighthouse");
    await press("Lock Borders");
    assert.equal(field("Feature name").disabled, true);
    await press("Unlock Borders");
    assert.equal(field("Feature name").disabled, false);
    await input(field("Metres per unit"), "-5");
    await press("Calibrate");
    assert.match(view.target.textContent, /positive metres/);
    await input(field("Metres per unit"), "2.5");
    await press("Calibrate");
    assert.match(view.target.textContent, /2.5 m \/ unit/);
    await press("Link entity");
    await click(view.target.querySelector(".map-link-panel"), "Link entity");
    assert.match(view.target.textContent, /Already linked/);
    await press("Unlink");
    await press("Undo");
    assert.match(view.target.textContent, /Already linked/);
    let applied;
    project.applyMapEdit = async (edit) => {
      applied = edit;
      return { map: { value: edit.descriptor }, layers: { value: edit.layers }, source: { id: "source" } };
    };
    await view.session.current.save();
    assert.equal(applied.linkMutations.length, 1);
    assert.equal(applied.linkMutations[0].locations.locations.length, 1);
    assert.equal(applied.descriptor.coordinateSpace.units.metresPerUnit, 2.5);
    await unmount(view.component);
    Object.assign(project, saved);
  }
  const derive = project.physicalMapDerivedEpoch;
  let physicalLoads = 0;
  project.physicalMapDerivedEpoch = async (...args) => {
    physicalLoads++;
    if (physicalLoads === 1) throw new Error("Background unavailable");
    return derive(...args);
  };
  const { target, component, session } = await mountEditor({ focusLinkId: "polar" });
  const studio = await render();
  assert.equal(physicalLoads, 0, "Studio opens without transferring the Physical editor raster");
  assert.deepEqual(inspected, [179640000, 88200000]);
  assert.match(target.textContent, /Beyond the Web Mercator view/);
  assert.equal(session.current.isDirty(), false);
  await choose(target.querySelector(".style-field select"), elevation.styleId);
  await settle();
  await choose(target.querySelector('[aria-label="Season"]'), "4");
  await render();
  await click(target, "Hide Borders");
  await click(target, "Physical map");
  assert.match(target.textContent, /Background unavailable/);
  assert.ok(target.querySelector(".studio"), "a failed background leaves Studio available");
  await click(target, "Physical map");
  assert.equal(physicalLoads, 2, "retry prepares the physical background");
  await frame();
  await frame();
  await settle();
  const physical = [...maps].at(-1);
  const physicalYear = target.querySelector('.epoch [aria-label="Years from epoch"]');
  assert.ok(physicalYear);
  const calls = [];
  project.physicalMapDerivedEpoch = async (id, offset) => {
    calls.push(offset);
    if (offset === -23) throw new Error("Epoch unavailable");
    return { ...(await derive(id, offset)), epochOffsetYears: offset };
  };
  await choose(physicalYear, "-17");
  assert.ok(target.querySelector('[aria-label="Export atlas"]').disabled);
  assert.ok([...target.querySelectorAll("button")].find((b) => b.textContent.trim() === "Atlas Studio").disabled);
  assert.match(target.querySelector(".epoch").textContent, /17 years before epoch/);
  await click(target, "Reset to reference epoch");
  assert.equal(target.querySelector('[aria-label="Export atlas"]').disabled, false);
  await choose(physicalYear, "-23");
  await new Promise((done) => setTimeout(done, 210));
  await settle();
  assert.deepEqual(calls, [-23], "coalesced and reset epochs skip redundant work");
  assert.equal(physicalYear.value, "0");
  assert.match(target.querySelector(".epoch-panel").textContent, /Epoch unavailable/);
  project.physicalMapDerivedEpoch = derive;
  assert.equal(session.current.isDirty(), false);
  assert.notEqual(physical, studio);
  assert.equal(physical.getView().getZoom(), 4);
  physical.getView().setCenter([-179.75, 24]);
  physical.getView().setZoom(6);
  await click(target, "Atlas Studio");
  const returned = await render();
  assert.equal(returned.getView().getZoom(), 6);
  assert.equal(target.querySelector(".style-field select").value, elevation.styleId);
  assert.equal(target.querySelector('[aria-label="Season"]').value, "4");
  assert.ok(target.querySelector('[aria-label="Show Borders"]'));
  assert.ok(Math.abs((returned.getView().getCenter()[0] / 20037508.34) * 180 + 179.75) < 0.001);
  assert.equal(session.current.isDirty(), false);
  await unmount(component);

  const picks = [];
  let cancelled = 0;
  const picking = await mountEditor({
    picking: true,
    onpick: (anchor) => picks.push(anchor),
    oncancelpick: () => cancelled++,
  });
  assert.equal(picking.target.querySelector(".studio"), null);
  const picker = [...maps].at(-1);
  picker.forEachFeatureAtPixel = () => undefined;
  picker.dispatchEvent({ type: "singleclick", pixel: [0, 0], coordinate: [-90, 45] });
  assert.deepEqual(picks, [{ kind: "point", point: [0.25, 0.25] }]);
  window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
  assert.equal(cancelled, 1);
  await unmount(picking.component);

  const quick = await mountEditor({ focusFeatureId: point.id });
  await render();
  assert.deepEqual(inspected, [2000000, 3000000]);
  assert.ok(quick.target.querySelector(".region-list li.active"));
  assert.equal(quick.session.current.isDirty(), false);
  assert.equal(await quick.session.current.preparePick(), true);
  assert.equal(quick.target.querySelector(".studio"), null);
  const physicalDialogs = await attach(DialogHost, {});
  await click(quick.target, "Polygon");
  const physicalDraw = [...maps]
    .at(-1)
    .getInteractions()
    .getArray()
    .find((item) => item.appendCoordinates);
  physicalDraw.appendCoordinates([
    [2, 3],
    [5, 6],
  ]);
  assert.equal(quick.session.current.pendingTask(), "unfinished shape");
  await click(quick.target, "Atlas Studio");
  await click(physicalDialogs.target, "Continue editing");
  assert.equal(quick.session.current.pendingTask(), "unfinished shape");
  assert.equal(quick.target.querySelector(".studio"), null);
  await click(quick.target, "Atlas Studio");
  await click(physicalDialogs.target, "Discard");
  await render();
  assert.ok(quick.target.querySelector(".studio"));
  assert.equal(quick.session.current.pendingTask(), null);
  assert.equal(quick.session.current.isDirty(), false);
  await click(quick.target, "Physical map");
  await frame();
  await frame();
  await settle();
  await click(quick.target, "Polygon");
  const drawingMap = [...maps].at(-1);
  drawingMap.getPixelFromCoordinate = ([x, y]) => [x * 10, y * 10];
  const sketch = drawingMap
    .getInteractions()
    .getArray()
    .find((item) => item.appendCoordinates);
  sketch.appendCoordinates([
    [2, 3],
    [5, 6],
    [8, 3],
  ]);
  sketch.finishDrawing();
  await settle();
  await click(quick.target, "Atlas Studio");
  await render();
  let savedFeatures;
  project.applyMapEdit = async (edit) => {
    savedFeatures = JSON.parse(new TextDecoder().decode(edit.bytes)).features;
    return { map: { value: edit.descriptor }, layers: { value: edit.layers }, source: { id: "source" } };
  };
  await quick.session.current.save();
  assert.equal(savedFeatures.length, 2);
  assert.ok(savedFeatures.every((feature) => feature.id !== continent.id));
  assert.ok(savedFeatures.some((feature) => feature.id === point.id));
  await unmount(physicalDialogs.component);
  await unmount(quick.component);

  let repair;
  const missing = await mountEditor({ focusLinkId: "lost", onrepair: (id) => (repair = id) });
  await render();
  await click(missing.target, "Rebind location");
  assert.equal(repair, "lost");
  assert.equal(missing.target.querySelector(".pick-overlay"), null);
  await unmount(missing.component);

  const fields = project.listFields;
  project.listFields = async () => {
    throw new Error("Project offline");
  };
  const offline = await mountEditor({ focusLinkId: "polar" });
  assert.ok(!offline.target.querySelector(".view-loading"));
  project.listFields = fields;
  project.listMapPins = async () => {
    throw new Error("Could not read pins");
  };
  checkReviewActions(offline.target, "Retry opening map");
  await click(offline.target, "Retry opening map");
  await render();
  assert.doesNotMatch(offline.target.textContent, /Rebind location/);
  project.listMapPins = async () => pins;
  const inspect = project.atlasStudioInspect;
  project.atlasStudioInspect = async () => {
    throw new Error("Point unavailable");
  };
  await click(offline.target, "Retry links");
  await render();
  assert.match(offline.target.textContent, /Readings unavailable/);
  project.atlasStudioInspect = inspect;
  await click(offline.target, "Retry readings");
  assert.deepEqual(inspected, [179640000, 88200000]);
  assert.doesNotMatch(offline.target.textContent, /Readings unavailable/);
  await unmount(offline.component);

  const available = project.atlasCapabilities;
  project.atlasCapabilities = async () => {
    throw Error("Capabilities temporarily unavailable");
  };
  const fallback = await mountEditor();
  assert.ok(fallback.target.querySelector(".map-host"));
  project.atlasCapabilities = available;
  await click(fallback.target, "Retry Atlas");
  await render();
  assert.ok(fallback.target.querySelector(".studio"));
  await unmount(fallback.component);

  // Empty worlds need an accessible first drawing layer. Locked layers remain read-only.
  const read = project.readAssetBytes;
  project.readAssetBytes = async () => new TextEncoder().encode(collection([]));
  project.listFields = async () => [(await fields())[0], { namespace: "maps", key: "layers", value: { layers: [] } }];
  const empty = await mountEditor();
  await render();
  await click(empty.target, "Draw");
  assert.match(empty.target.textContent, /Create a layer/);
  await click(empty.target, "Create");
  assert.equal(empty.session.current.isDirty(), true);
  assert.ok(empty.target.querySelector(".tools"));
  await click(empty.target, "Undo");
  assert.equal(empty.session.current.isDirty(), false);
  await unmount(empty.component);
  project.listFields = fields;
  project.readAssetBytes = read;
  layer.locked = true;
  const locked = await mountEditor();
  await render();
  await click(locked.target, "Draw");
  assert.match(locked.target.textContent, /Unlock this layer in Physical map/);
  assert.ok(
    [...locked.target.querySelectorAll(".tools button")].find((b) => b.textContent.trim() === "Polygon").disabled,
  );
  assert.equal(locked.session.current.isDirty(), false);
  await unmount(locked.component);
  layer.locked = false;

  project.atlasStudioOpen = async () => {
    throw Error("failed to open");
  };
  const failed = await mountEditor({ focusLinkId: "place" });
  assert.ok(!failed.target.querySelector(".view-loading"));
  assert.ok(!failed.target.querySelector(".map-mode-switch button").disabled);
  project.atlasStudioOpen = open;
  await click(failed.target, "Retry");
  await render();
  assert.deepEqual(inspected, [2000000, 3000000]);
  await click(failed.target, "Draw");
  const field = failed.target.querySelector(".region-name");
  field.value = "River port";
  field.dispatchEvent(new window.Event("change", { bubbles: true }));
  await settle();
  assert.ok(failed.session.current.isDirty());
  project.atlasStudioOpen = async () => {
    throw Error("refresh failed");
  };
  await click(failed.target, "Refresh Atlas");
  assert.ok(failed.target.querySelector(".frame .error"));
  assert.ok(!failed.target.querySelector(".view-loading"));
  assert.equal(field.value, "River port");
  const late = Promise.withResolvers();
  const closed = [];
  project.atlasStudioClose = async (token) => closed.push(token);
  project.atlasStudioOpen = () => late.promise;
  await click(failed.target, "Retry");
  await click(failed.target, "Physical map");
  await frame();
  await frame();
  await settle();
  late.resolve({ sessionToken: "late" });
  await settle();
  assert.ok(closed.includes("late"));
  assert.equal(failed.target.querySelector(".studio"), null);
  assert.ok(failed.session.current.isDirty());
  project.atlasStudioOpen = open;
  await click(failed.target, "Atlas Studio");
  await render();
  await click(failed.target, "Draw");
  assert.equal(failed.target.querySelector(".region-name").value, "River port");
  const dialogs = await attach(DialogHost, {});
  let attempts = 0;
  project.applyMapEdit = async () => {
    attempts++;
    throw Error("field revision conflict");
  };
  await click(failed.target, "Export atlas");
  await click(dialogs.target, "Cancel");
  assert.equal(attempts, 0);
  await click(failed.target, "Export atlas");
  await click(dialogs.target, "Save and preview");
  await settle();
  assert.equal(attempts, 1);
  assert.equal(failed.target.querySelector(".atlas-modal"), null);
  let recovery;
  project.mapsRecoveryExport = async (_, bytes) => {
    recovery = JSON.parse(new TextDecoder().decode(bytes));
    return "draft.json";
  };
  checkReviewActions(failed.target, "Export draft", "Reload saved map", "Keep editing");
  await click(failed.target, "Export draft");
  assert.match(recovery.geojson, /River port/);
  await click(failed.target, "Reload saved map");
  await click(dialogs.target, "Cancel");
  assert.ok(failed.session.current.isDirty());
  await click(failed.target, "Keep editing");
  project.applyMapEdit = async (edit) => {
    attempts++;
    assert.match(new TextDecoder().decode(edit.bytes), /River port/);
    return { map: { value: edit.descriptor }, layers: { value: edit.layers }, source: { id: "source" } };
  };
  await click(failed.target, "Export atlas");
  await click(dialogs.target, "Save and preview");
  await settle();
  assert.equal(attempts, 2);
  assert.equal(failed.session.current.isDirty(), false);
  assert.ok(failed.target.querySelector(".atlas-modal"));
  await unmount(dialogs.component);
  await unmount(failed.component);
}
globalThis.setInterval = interval;
await window.happyDOM.close();
console.log("Mounted Atlas Studio and export selections passed");
