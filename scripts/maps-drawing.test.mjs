import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/maps-drawing");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: { entry: resolve(root, "scripts/maps-drawing-entry.ts"), formats: ["es"], fileName: () => "drawing.js" },
  },
});
const window = new Window();
const { document } = window;
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
mockIPC(async () => null, { shouldMockEvents: true });
const { mount, unmount, Editor, Canvas, NativeVectorSession, OlMap, Draw, Modify, Select, Translate, project } =
  await import(pathToFileURL(resolve(outDir, "drawing.js")).href);
let map;
const viewport = OlMap.prototype.getViewport;
OlMap.prototype.getViewport = function () {
  map = this;
  return viewport.call(this);
};
const descriptor = {
  schemaVersion: 1,
  provider: { id: "daena-openlayers" },
  sourceAssetId: "source",
  coordinateSpace: { kind: "image", origin: "top-left", extent: [0, 0, 900, 600], units: "pixels" },
};
Object.assign(project, {
  listFields: async () => [
    { namespace: "maps", key: "map", value: descriptor },
    { namespace: "maps", key: "layers", value: { layers: [] } },
  ],
  listAssets: async () => [{ id: "source" }],
  listMapPins: async () => [],
  atlasCapabilities: async () => ({}),
  readAssetBytes: async () => new TextEncoder().encode('{"type":"FeatureCollection","features":[]}'),
});
const session = new NativeVectorSession();
let app = mount(Editor, { target: document.body, props: { mapId: "test", session } });
const update = () => new Promise((done) => setTimeout(done, 10));
const button = (label) =>
  [...document.querySelectorAll("button")].find(
    (node) =>
      !node.closest("[hidden]") && (node.textContent.trim() === label || node.getAttribute("aria-label") === label),
  );
const click = async (label) => {
  const node = button(label);
  assert(node && !node.disabled, label + " unavailable: " + document.body.textContent.slice(-600));
  node.click();
  await update();
};
const key = async (key, options = {}) => {
  window.dispatchEvent(new window.KeyboardEvent("keydown", { key, ...options }));
  await update();
};
const interaction = (Type) =>
  map
    .getInteractions()
    .getArray()
    .find((item) => item instanceof Type);
try {
  await update();
  await click("New drawing layer");
  // The DOM fixture has no layout. Use pixel coordinates for sketch hit testing.
  map.getPixelFromCoordinate = ([x, y]) => [x, -y];
  const draw = interaction(Draw);
  draw.appendCoordinates([
    [50, 50],
    [200, 50],
    [170, 180],
  ]);
  await update();
  assert.equal(session.current.pendingTask(), "unfinished shape");
  assert.equal(button("Finish").disabled, false);
  await key("Backspace");
  assert.equal(button("Finish").disabled, true);
  await key(" ", { code: "Space" });
  window.dispatchEvent(new window.KeyboardEvent("keyup", { code: "Space" }));
  assert.equal(interaction(Draw), draw);
  draw.appendCoordinates([[150, 160]]);
  await key("Enter");
  assert.equal(session.current.pendingTask(), null);
  assert.equal(interaction(Translate).getActive(), true);
  assert.equal(interaction(Modify).getActive(), false);
  await click("Edit points");
  assert.equal(interaction(Translate).getActive(), false);
  assert.equal(interaction(Modify).getActive(), true);
  await key("Delete");
  assert.equal(interaction(Select).getFeatures().getLength(), 1);
  await key("Escape");
  await click("Draw another");
  interaction(Draw).appendCoordinates([
    [60, 70],
    [120, 80],
  ]);
  await key("Escape");
  assert.equal(session.current.pendingTask(), null);
  const shapes = [...document.querySelectorAll("summary")].find((item) => item.textContent.includes("Shapes (1)"));
  assert(shapes);
  shapes.parentElement.open = true;
  await update();
  await click("Polygon 1");
  const name = document.querySelector('input[aria-label="Shape name"]');
  name.value = "North Island";
  name.dispatchEvent(new window.Event("change", { bubbles: true }));
  await update();
  assert(button("North Island"));
  await click("Duplicate");
  assert.match(shapes.textContent, /Shapes \(2\)/);
  await click("Undo");
  assert.match(shapes.textContent, /Shapes \(1\)/);
  await click("Lock Layer 1");
  assert(button("Region").disabled);
  assert(button("New drawing layer"));
  await click("Unlock Layer 1");
  await click("Hide Layer 1");
  assert(button("Region").disabled);
  assert(button("North Island").disabled);
  await click("Show Layer 1");
  await click("Drawing layer");
  await click("Line");
  interaction(Draw).appendCoordinates([
    [30, 30],
    [200, 180],
  ]);
  await update();
  await click("Finish");
  const move = document.querySelector('select[aria-label="Move shapes to layer"]');
  move.value = [...move.options].find((option) => option.textContent === "Layer 1").value;
  move.dispatchEvent(new window.Event("change", { bubbles: true }));
  await update();
  assert.match(shapes.textContent, /Shapes \(2\)/);
  await key("z", { ctrlKey: true });
  assert.match(shapes.textContent, /Shapes \(1\)/);
  await click("Layers and properties");
  assert.equal(button("Layers and properties").getAttribute("aria-expanded"), "false");

  await unmount(app);
  const original = {
    type: "Feature",
    id: "coast",
    geometry: {
      type: "Polygon",
      coordinates: [
        [
          [10, 10],
          [80, 10],
          [80, 80],
          [10, 10],
        ],
      ],
    },
    properties: { daena: { layerId: "base", semanticType: "land", name: "North Coast" } },
  };
  project.readAssetBytes = async () =>
    new TextEncoder().encode(JSON.stringify({ type: "FeatureCollection", features: [original] }));
  app = mount(Editor, { target: document.body, props: { mapId: "imported", session } });
  await update();
  const imported = document.querySelector('[aria-label="Imported geography"] details');
  imported.open = true;
  await update();
  await click("North Coast");
  assert(!button("Edit points"));
  await click("Copy to drawing layer");
  assert(button("Edit points"));
  assert.equal(document.querySelectorAll(".layer-card").length, 1);
  const copy = interaction(Select).getFeatures().item(0);
  assert.notEqual(copy.getId(), original.id);
  const before = copy.getGeometry().getCoordinates();
  await click("Edit points");
  const changed = structuredClone(before);
  changed[0][1][0] += 15;
  copy.getGeometry().setCoordinates(changed);
  interaction(Modify).dispatchEvent("modifyend");
  await update();
  await click("Undo");
  assert.deepEqual(copy.getGeometry().getCoordinates(), before, "undo must restore the rendered geometry");
  await click("Done");
  await click("Undo");
  assert.equal(document.querySelectorAll(".layer-card").length, 0);
  assert(button("North Coast"));
  assert.equal(session.current.isDirty(), false);

  await unmount(app);
  let canvas = null;
  let batch;
  const props = {
    session,
    canvas,
    onback: () => {},
    onsaved: (entity) => {
      canvas = entity;
    },
  };
  app = mount(Canvas, { target: document.body, props });
  await update();
  assert.equal(session.current.isDirty(), false);
  await click("Draw a map");
  await click("Back to canvas");
  await click("Remove frame");
  assert.equal(session.current.isDirty(), false);
  await click("Undo layout");
  const drawIsland = async (x) => {
    await click("Edit map");
    map.getPixelFromCoordinate = ([a, b]) => [a, -b];
    interaction(Draw).appendCoordinates([
      [x, 50],
      [x + 100, 50],
      [x + 70, 180],
    ]);
    await update();
    assert.equal(session.current.pendingTask(), "unfinished shape");
    await click("Finish");
    await click("Back to canvas");
    assert.equal(document.querySelectorAll(".ol-viewport").length, 0);
  };
  await click("Select Map 1");
  await drawIsland(50);
  const board = document.querySelector('[aria-label="Canvas frames"]');
  const drag = async (target, x, y, right, bottom) => {
    target.setPointerCapture = () => {};
    for (const [type, clientX, clientY] of [
      ["pointerdown", x, y],
      ["pointermove", right, bottom],
      ["pointerup", right, bottom],
    ]) {
      target.dispatchEvent(new window.PointerEvent(type, { pointerId: 1, button: 0, bubbles: true, clientX, clientY }));
      await update();
    }
  };
  await click("Draw frame");
  await drag(board, 704, 0, 1504, 500);
  const paper = button("Select Map 2");
  const resize = document.querySelector("[data-resize]");
  const arrow = (target, key) =>
    target.dispatchEvent(new window.KeyboardEvent("keydown", { key, bubbles: true, shiftKey: true }));
  arrow(resize, "ArrowRight");
  await update();
  arrow(paper, "ArrowRight");
  await update();
  await drawIsland(250);
  await click("Undo layout");
  assert.equal(document.querySelectorAll(".paper path").length, 2);
  await click("Select Map 1");
  await click("Edit map");
  await click("Undo");
  await click("Back to canvas");
  assert.equal(document.querySelectorAll(".paper path").length, 1);
  await click("Edit map");
  await click("Redo");
  await click("Back to canvas");
  const requests = [];
  project.getEntity = async (id) => ({ id, name: batch.newMaps.find((m) => m.id === id)?.name ?? batch.name });
  project.saveMapCanvas = async (input, request) => {
    requests.push(request);
    if (requests.length === 1) throw Error("No reply");
    batch = input;
    return { revision: "r1" };
  };
  await click("Save canvas and new maps");
  assert.equal(session.current.isDirty(), true);
  await click("Save canvas and new maps");
  assert.equal(requests[0], requests[1]);
  assert.equal(batch.layout.frames.length, 2);
  const [first, second] = batch.newMaps;
  assert.notEqual(first.id, second.id);
  assert.notEqual(first.descriptor.sourceAssetId, second.descriptor.sourceAssetId);
  assert.notEqual(first.layers.layers[0].id, second.layers.layers[0].id);
  assert.deepEqual(
    batch.layout.frames.map((f) => f.mapId),
    [first.id, second.id],
  );
  assert.equal(batch.layout.frames[1].x, 704);
  assert.equal(batch.layout.frames[1].width, 810);
  assert.equal(second.descriptor.coordinateSpace.extent[2], 800);
  assert.deepEqual(
    batch.newMaps.map((m) => m.collection.features[0].geometry.coordinates[0][0][0]),
    [50, 250],
  );
  assert.equal(session.current.isDirty(), false);
  await unmount(app);
  project.listFields = async (id) => {
    if (id === canvas.id) return [{ namespace: "maps", key: "canvasLayout", value: batch.layout, revision: "r1" }];
    const m = batch.newMaps.find((m) => m.id === id);
    return [
      { namespace: "maps", key: "map", value: m.descriptor },
      { namespace: "maps", key: "layers", value: m.layers },
    ];
  };
  project.listAssets = async (id) => [{ id: batch.newMaps.find((m) => m.id === id).descriptor.sourceAssetId }];
  project.readAssetBytes = async (id) =>
    new TextEncoder().encode(JSON.stringify(batch.newMaps.find((m) => m.descriptor.sourceAssetId === id).collection));
  app = mount(Canvas, { target: document.body, props: { ...props, canvas } });
  await update();
  assert.equal(document.querySelectorAll(".paper path").length, 2);
  await drag(document.querySelector('[aria-label="Canvas frames"]'), 20, 40, 120, 90);
  assert.equal(document.querySelector(".frame").style.left, "100px");
  await click("Zoom in");
  await click("Fit all");
  assert.equal(session.current.isDirty(), false);
  await click("Select Map 2");
  await click("Edit map");
  await click("Add layer");
  await click("Back to canvas");
  assert.equal(session.current.isDirty(), true);
  await drag(button("Select Map 2"), 20, 40, 120, 90);
  let moved;
  project.saveMapCanvas = async (input) => {
    moved = input;
    return { revision: "r2" };
  };
  await click("Save layout");
  assert.equal(moved.expectedRevision, "r1");
  assert.equal(moved.layout.frames[1].x, 804);
  assert.deepEqual(moved.newMaps, []);
  assert.equal(session.current.isDirty(), true, "saving layout must not save edits to an existing map");
  await click("Select Map 1");
  await click("Edit map");
  assert.equal(document.querySelectorAll(".focused-frame:not([hidden]) .layer-card").length, 1);
  await click("Back to canvas");
  await click("Select Map 2");
  await click("Edit map");
  assert.equal(document.querySelectorAll(".focused-frame:not([hidden]) .layer-card").length, 2);
  await click("Undo");
  await click("Back to canvas");
  assert.equal(session.current.isDirty(), false);
} finally {
  await unmount(app);
  clearMocks();
  await window.happyDOM.close();
}
console.log("Map drawing, shape editing and layer controls passed");
