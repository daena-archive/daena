import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { mockIPC, clearMocks, mockWindows } from "@tauri-apps/api/mocks";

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
mockWindows("main");
const {
  mount,
  unmount,
  Webview,
  Editor,
  Canvas,
  NativeVectorSession,
  OlMap,
  Draw,
  Modify,
  Select,
  Translate,
  project,
} = await import(pathToFileURL(resolve(outDir, "drawing.js")).href);
let drop;
Webview.prototype.onDragDropEvent = async (handler) => {
  drop = handler;
  return () => {
    if (drop === handler) drop = undefined;
  };
};
const dropOn = async (target) => {
  document.elementFromPoint = () => target;
  drop({ payload: { type: "drop", paths: ["Districts.geojson"], position: { x: 100, y: 80 } } });
  await update();
};
let map;
const renderers = new WeakMap();
const viewport = OlMap.prototype.getViewport;
OlMap.prototype.getViewport = function () {
  map = this;
  const element = viewport.call(this);
  renderers.set(element, this);
  return element;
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
  renderers
    .get(document.querySelector(".ol-viewport"))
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
  // Give the pane a desktop width while keeping the synthetic board in
  // board coordinates for drag/resize assertions.
  const nativeWidth = Object.getOwnPropertyDescriptor(window.HTMLElement.prototype, "clientWidth");
  Object.defineProperty(window.HTMLElement.prototype, "clientWidth", {
    configurable: true,
    get() {
      return this.matches(".canvas-workspace,.native-vector-editor") ? 1360 : (nativeWidth?.get?.call(this) ?? 0);
    },
  });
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
    const stroke = interaction(Draw);
    const live = document.querySelector(".live-frame .ol-viewport");
    assert(live);
    await click("Focus");
    assert.equal(interaction(Draw), stroke);
    assert.equal(session.current.pendingTask(), "unfinished shape");
    assert(document.querySelector(".focus-mode .live-frame"));
    await click("In place");
    assert.equal(document.querySelector(".live-frame .ol-viewport"), live);
    assert.equal(interaction(Draw), stroke);
    if (x === 250) {
      await key("[", { altKey: true, code: "BracketLeft" });
      assert.equal(session.current.pendingTask(), "unfinished shape");
      assert.equal(interaction(Draw), stroke, "switching frames cannot cancel an unfinished sketch");
    }
    await click("Finish");
    assert(document.querySelector(".feature-inspector [aria-label='Feature name']"));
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
  project.canvasMaps = async () =>
    batch.newMaps.map((m) => ({
      ...m,
      coordinateSpace: m.descriptor.coordinateSpace,
      archiveRevision: null,
      canvases: ["Atlas"],
    }));
  app = mount(Canvas, { target: document.body, props: { ...props, canvas } });
  await update();
  assert.equal(document.querySelectorAll(".paper path").length, 2);
  await drag(document.querySelector('[aria-label="Canvas frames"]'), 20, 40, 120, 90);
  assert.equal(document.querySelector(".frame").style.left, "100px");
  await click("Zoom in");
  await click("Fit all");
  assert.equal(session.current.isDirty(), false);
  await click("Go to Map 1");
  const widthField = document.querySelector('[aria-label="Frame width"]');
  assert.equal(widthField.value, "640");
  widthField.value = "900";
  widthField.dispatchEvent(new window.Event("change", { bubbles: true }));
  await update();
  assert.equal(document.querySelector(".frame.active").style.width, "900px");
  await click("Undo layout");
  assert.equal(widthField.value, "640");
  assert.equal(session.current.isDirty(), false);
  const beforeEdit = document.querySelector(".frame.active").getAttribute("style");
  button("Select Map 1").dispatchEvent(new window.MouseEvent("dblclick", { bubbles: true }));
  await update();
  const surrounding = button("Switch to Map 2");
  assert(surrounding);
  const liveMap = renderers.get(document.querySelector(".ol-viewport"));
  liveMap.setSize([420, 280]);
  await click("Zoom map in");
  const closeZoom = liveMap.getView().getZoom();
  await click("Fit map");
  const wholeMapZoom = liveMap.getView().getZoom();
  assert(wholeMapZoom < closeZoom);
  await drag(surrounding, 50, 40, 150, 90);
  assert.equal(session.current.isDirty(), false);
  await click("Center frame");
  assert.equal(liveMap.getView().getZoom(), wholeMapZoom, "centering the board preserves the inner map camera");
  await dropOn(surrounding);
  assert.match(document.querySelector('[role="alert"]').textContent, /Drop on the map being edited/);
  await click("Dismiss");
  await click("Back to canvas");
  assert.equal(document.querySelector(".frame.active").getAttribute("style"), beforeEdit);
  assert.equal(session.current.isDirty(), false);
  button("Go to Map 1").dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await update();
  await click("Go to Map 2");
  assert.match(document.querySelector(".live-caption").textContent, /Map 2/);
  button("Switch to Map 1").dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await update();
  assert.match(document.querySelector(".live-caption").textContent, /Map 1/);
  await click("Back to canvas");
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

  // Navigate a linked map without changing the layout, and keep one interactive renderer.
  await click("Previous frame");
  assert.equal(document.querySelector('[aria-label="Select frame"]').value, batch.layout.frames[0].id);
  await click("Zoom to frame");
  await click("Edit map");
  await click("Next frame");
  assert.equal(document.querySelectorAll(".ol-viewport").length, 1);
  assert.match(document.querySelector(".focused-frame:not([hidden])").textContent, /Map 2/);
  await session.current.focusFrame({ mapEntityId: first.id, featureId: first.collection.features[0].id });
  await update();
  assert.match(document.querySelector(".focused-frame:not([hidden])").textContent, /Map 1/);
  assert.equal(interaction(Select).getFeatures().item(0)?.getId(), first.collection.features[0].id);
  await click("Focus");
  await click("In place");
  assert.equal(interaction(Select).getFeatures().item(0)?.getId(), first.collection.features[0].id);
  assert.equal(session.current.isDirty(), false);
  project.listMapPins = async () => [
    {
      id: "coast",
      entityId: "place",
      anchor: { kind: "provider-feature", featureId: second.collection.features[0].id, fallbackPoint: [0.2, 0.2] },
    },
  ];
  await session.current.focusFrame({ mapEntityId: second.id, linkId: "coast" });
  await update();
  assert.equal(interaction(Select).getFeatures().item(0)?.getId(), second.collection.features[0].id);
  project.listMapPins = async () => [];
  await key("[", { altKey: true, code: "BracketLeft" });
  assert.match(document.querySelector(".focused-frame:not([hidden])").textContent, /Map 1/);
  await key("]", { altKey: true, code: "BracketRight" });
  await click("Back to canvas");
  assert.equal(document.querySelector('[aria-label="Select frame"]').value, batch.layout.frames[1].id);
  assert.equal(session.current.isDirty(), false);

  // The native reader already assigned new identities to the selected file.
  const vectorFile = () => {
    const layerId = crypto.randomUUID();
    return {
      kind: "geojson",
      name: "Districts.geojson",
      collection: {
        type: "FeatureCollection",
        features: [
          {
            type: "Feature",
            id: crypto.randomUUID(),
            geometry: {
              type: "Polygon",
              coordinates: [
                [
                  [10, 10],
                  [60, 10],
                  [60, 40],
                  [10, 10],
                ],
              ],
            },
            properties: {
              daena: {
                name: "Port",
                semanticType: "region",
                layerId,
                style: null,
                label: null,
                custom: { port: true },
              },
            },
          },
          {
            type: "Feature",
            id: crypto.randomUUID(),
            geometry: { type: "Point", coordinates: [20, 20] },
            properties: {
              daena: { name: "Market", semanticType: "marker", layerId, style: null, label: null, custom: {} },
            },
          },
        ],
      },
    };
  };
  project.pickCanvasFile = async () => "Districts.geojson";
  project.previewCanvasFile = async () => vectorFile();
  project.validateCanvasVectors = async (_desc, _layers, collection) => collection;
  const modalClick = async (label) => {
    const dialog = document.querySelector("dialog[open]");
    const button = [...dialog.querySelectorAll("button")].find((b) => b.textContent.trim() === label);
    assert(button && !button.disabled, label + " unavailable: " + dialog.textContent);
    button.click();
    await update();
  };
  await dropOn(button("Select Map 1"));
  assert.match(document.querySelector("dialog").textContent, /Map 1/);
  await modalClick("Cancel");
  assert.equal(session.current.isDirty(), false);
  await click("Import here");
  assert.match(document.querySelector("dialog").textContent, /Map 2/);
  await modalClick("Cancel");
  assert.equal(session.current.isDirty(), false);
  await click("Import here");
  await modalClick("Add layer");
  const visibleEditor = () => document.querySelector(".focused-frame:not([hidden])");
  assert.match(visibleEditor().textContent, /Districts/);
  await click("Undo");
  assert.equal(visibleEditor().querySelectorAll(".layer-card").length, 1);
  assert.equal(session.current.isDirty(), false);
  await click("Redo");
  assert.equal(visibleEditor().querySelectorAll(".layer-card").length, 2);
  await click("Import file");
  await modalClick("Add layer");
  assert.equal(visibleEditor().querySelectorAll(".layer-card").length, 3);
  await click("Undo");
  await click("Back to canvas");
  assert.equal(document.querySelectorAll(".paper path").length, 4);
  await unmount(app);

  // Place saved authored maps without republishing their sources.
  const savedMaps = batch.newMaps;
  let archived = false;
  project.canvasMaps = async () =>
    savedMaps.map((m) => ({
      ...m,
      coordinateSpace: m.descriptor.coordinateSpace,
      archiveRevision: archived && m.id === first.id ? "archived" : null,
      canvases: ["Atlas"],
    }));
  project.getEntity = async (id) =>
    id === first.id && archived ? null : (savedMaps.find((m) => m.id === id) ?? { id, name: "Links" });
  app = mount(Canvas, { target: document.body, props });
  await update();
  await click("Add existing map");
  await modalClick("Cancel");
  assert.equal(session.current.isDirty(), false);
  await click("Add existing map");
  const search = document.querySelector('[aria-label="Search saved maps"]');
  search.value = "map 1";
  search.dispatchEvent(new window.Event("input", { bubbles: true }));
  await update();
  assert(!button("Place Map 2"));
  await click("Place Map 1");
  assert.equal(session.current.hasFrame(first.id), true);
  assert.equal(document.querySelectorAll(".paper path").length, 1);
  await click("Add existing map");
  assert(button("Place Map 1").disabled);
  await modalClick("Cancel");
  await click("Edit map");
  await click("Add layer");
  await click("Back to canvas");
  await click("Undo layout");
  assert(session.current.hasFrame(first.id), "undo cannot hide a dirty original");
  await click("Dismiss");
  await click("Edit map");
  await click("Undo");
  await click("Back to canvas");
  await click("Save canvas");
  assert.deepEqual(moved.newMaps, []);
  assert.equal(moved.layout.frames[0].mapId, first.id);
  const originalFrame = moved.layout.frames[0].id;
  await click("Remove frame");
  await click("Add existing map");
  await click("Place Map 1");
  assert.equal(document.querySelector(".frame").dataset.id, originalFrame);
  archived = true;
  session.current.refreshFrame(first.id);
  await update();
  assert.equal(session.current.hasFrame(first.id), false);
  project.restoreEntity = async (id, options) => {
    assert.equal(options.expectedRevision, "archived");
    assert.equal(id, first.id);
    archived = false;
  };
  await click("Restore map");
  assert.equal(session.current.hasFrame(first.id), true);
  await click("Remove frame");
  await click("Save layout");
  assert.deepEqual(moved.layout.frames, []);
  assert.deepEqual(moved.newMaps, []);
  await unmount(app);

  app = mount(Canvas, { target: document.body, props });
  await update();
  await click("Import file");
  await modalClick("Cancel");
  assert.equal(session.current.isDirty(), false);
  await dropOn(document.querySelector('[aria-label="Canvas frames"]'));
  assert.match(document.querySelector("dialog").textContent, /New frame/);
  await modalClick("Create frame");
  assert.equal(document.querySelectorAll(".paper path").length, 2);
  await click("Edit map");
  await click("Import file");
  const checks = document.querySelectorAll("dialog input[type=checkbox]");
  checks[checks.length - 1].click();
  await update();
  await modalClick("Add layer");
  await click("Back to canvas");
  await click("Import file");
  const select = document.querySelector("dialog select");
  select.value = "geographic";
  select.dispatchEvent(new window.Event("change", { bubbles: true }));
  await update();
  await modalClick("Create frame");
  // The fixture doesn't decode raster pixels. Board previews still use real blob URLs.
  project.previewCanvasFile = async () => ({
    kind: "image",
    name: "Scan.png",
    width: 600,
    height: 400,
    image: {
      id: crypto.randomUUID(),
      mimeType: "image/png",
      data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=",
    },
  });
  await click("Import file");
  await modalClick("Create frame");
  assert.equal(document.querySelectorAll(".paper image").length, 1);
  await click("Undo layout");
  assert.equal(document.querySelectorAll(".paper image").length, 0);
  await click("Redo layout");
  assert.equal(document.querySelectorAll(".paper image").length, 1);
  project.saveMapCanvas = async (input) => {
    batch = input;
    return { revision: "r3" };
  };
  await click("Save canvas and new maps");
  const [local, world, scan] = batch.newMaps;
  assert.equal(batch.layout.frames[0].x, 100);
  assert.equal(batch.layout.frames[0].y, 80);
  assert.equal(local.layers.layers.length, 2);
  assert.equal(local.layers.layers[0].locked, false);
  assert.equal(local.layers.layers[1].locked, true);
  assert.equal(local.collection.features.length, 4);
  assert.equal(new Set(local.collection.features.map((f) => f.id)).size, 4);
  assert.equal(
    local.collection.features.find((f) => f.properties.daena.name === "Port").properties.daena.custom.port,
    true,
  );
  assert.equal(world.descriptor.coordinateSpace.kind, "geographic");
  assert.deepEqual(scan.descriptor.coordinateSpace.extent, [0, 0, 600, 400]);
  assert.equal(scan.descriptor.coordinateSpace.origin, "top-left");
  assert.equal(scan.descriptor.backgrounds[0].locked, true);
  assert.equal(scan.descriptor.backgrounds[0].assetId, scan.images[0].id);
  assert.equal(scan.layers.layers[0].locked, false);
  await unmount(app);

  // Traverse a large saved board without mounting an editor per preview.
  const fifty = Array.from({ length: 50 }, (_, i) => ({
    id: crypto.randomUUID(),
    mapId: crypto.randomUUID(),
    x: 700 * i,
    y: 0,
    width: 640,
    height: 420,
  }));
  project.canvasMaps = async () =>
    fifty.map((frame, i) => ({
      id: frame.mapId,
      name: "Region " + (i + 1),
      coordinateSpace: descriptor.coordinateSpace,
      archiveRevision: null,
      canvases: ["Regions"],
    }));
  project.listFields = async (id) =>
    id === canvas.id
      ? [{ namespace: "maps", key: "canvasLayout", value: { schemaVersion: 1, frames: fifty }, revision: "regions" }]
      : [
          { namespace: "maps", key: "map", value: descriptor },
          { namespace: "maps", key: "layers", value: { layers: [] } },
        ];
  project.listAssets = async () => [{ id: "source" }];
  project.readAssetBytes = async () =>
    new TextEncoder().encode(JSON.stringify({ type: "FeatureCollection", features: [original] }));
  app = mount(Canvas, { target: document.body, props: { ...props, canvas } });
  await update();
  assert.equal(document.querySelectorAll(".paper path").length, 50, "legacy geography appears in each preview");
  await click("Next frame");
  await click("Edit map");
  for (let i = 1; i < 50; ++i) {
    await click("Next frame");
    assert.equal(document.querySelectorAll(".ol-viewport").length, 1);
  }
  await click("Back to canvas");
  assert.equal(document.querySelectorAll(".ol-viewport").length, 0);
  assert.equal(document.querySelector('[aria-label="Select frame"]').value, fifty[49].id);
  assert.equal(session.current.isDirty(), false);
  if (nativeWidth) Object.defineProperty(window.HTMLElement.prototype, "clientWidth", nativeWidth);
} finally {
  await unmount(app);
  clearMocks();
  await window.happyDOM.close();
}
console.log("Map drawing, shape editing and layer controls passed");
