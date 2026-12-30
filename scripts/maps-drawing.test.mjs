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
  Snap,
  checkPaths,
  arrange,
  snapFrame,
  scaleBar,
  paintSheet,
  translateGroup,
  frameCopy,
  prepareImport,
  identity,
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

const change = async (node, value) => {
  node.value = value;
  node.dispatchEvent(new window.Event("change", { bubbles: true }));
  await update();
};
const overlayFeature = (kind) =>
  map
    .getLayers()
    .getArray()
    .flatMap((layer) => layer.getSource?.()?.getFeatures?.() ?? [])
    .find((feature) => feature.get("kind") === kind);
const singleClick = async (coordinate) => {
  map.dispatchEvent({
    type: "singleclick",
    pixel: map.getPixelFromCoordinate(coordinate),
    coordinate,
    originalEvent: new window.MouseEvent("click"),
  });
  await update();
};
try {
  const outer = [
    [0, 0],
    [100, 0],
    [100, 100],
    [0, 100],
    [0, 0],
  ];
  const hole = [
    [10, 10],
    [20, 10],
    [20, 20],
    [10, 10],
  ];
  assert.equal(checkPaths([outer, hole], true), null);
  assert.match(checkPaths([outer, hole.map(([x, y]) => [x + 100, y])], true).message, /inside/);
  assert.match(checkPaths([outer, hole.map(([x, y]) => [x + 85, y])], true).message, /cross/);
  assert.match(
    checkPaths(
      [
        [
          [0, 0],
          [1, 1],
          [2, 2],
          [0, 0],
        ],
      ],
      true,
    ).message,
    /overlap/,
  );
  await update();
  await click("Add drawing layer");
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
  assert.deepEqual(overlayFeature("sketch-start").getGeometry().getCoordinates(), [50, 50]);
  await click("Pause snap");
  assert(!interaction(Snap).getActive());
  await key("\\");
  assert(interaction(Snap).getActive());
  assert.equal(interaction(Draw), draw);
  await key("Backspace");
  assert.equal(button("Finish").disabled, true);
  await key(" ", { code: "Space" });
  window.dispatchEvent(new window.KeyboardEvent("keyup", { code: "Space" }));
  assert.equal(interaction(Draw), draw);
  draw.appendCoordinates([
    [50, 160],
    [200, 160],
  ]);
  await update();
  assert(button("Finish").disabled);
  assert.match(document.body.textContent, /Edges 2 and 4 cross/);
  assert.equal(overlayFeature("invalid-edges").getGeometry().getCoordinates().length, 2);
  await key("Enter");
  assert.equal(session.current.pendingTask(), "unfinished shape");
  await key("Backspace");
  await key("Backspace");
  draw.appendCoordinates([
    [200, 160],
    [50, 160],
  ]);
  await update();
  assert(!overlayFeature("invalid-edges"));
  assert(!button("Finish").disabled);
  await key("Enter");
  assert.equal(session.current.pendingTask(), null);
  assert.equal(interaction(Translate).getActive(), true);
  assert(!overlayFeature("sketch-start"));
  assert.equal(interaction(Snap).getActive(), false, "snapping must not redirect selection clicks");
  assert.equal(interaction(Modify).getActive(), false);
  await click("Edit points");
  assert.equal(interaction(Translate).getActive(), false);
  assert.equal(interaction(Modify).getActive(), true);
  await key("Delete");
  assert.equal(interaction(Select).getFeatures().getLength(), 1);
  const selected = () => interaction(Select).getFeatures().item(0);
  const ring = () => selected().getGeometry().getCoordinates()[0];
  const rectangle = structuredClone(ring());
  assert.equal(rectangle.length, 5);
  assert.deepEqual(overlayFeature("vertices").getGeometry().getCoordinates(), rectangle);
  assert(button("Remove point").disabled);
  await singleClick(rectangle[2]);
  await click("Remove point");
  assert.equal(ring().length, 4);
  await singleClick(ring()[1]);
  assert(button("Remove point").disabled, "do not collapse a ring");
  await click("Undo");
  assert.deepEqual(ring(), rectangle);
  const modifyPoint = (point) => {
    const next = structuredClone(ring());
    next[1] = point;
    interaction(Modify).dispatchEvent("modifystart");
    selected().getGeometry().setCoordinates([next]);
    assert.deepEqual(overlayFeature("vertices").getGeometry().getCoordinates(), next);
  };
  modifyPoint(rectangle[2]);
  interaction(Modify).dispatchEvent("modifyend");
  await update();
  assert.deepEqual(ring(), rectangle);
  assert.match(document.body.textContent, /Edit reverted/);
  modifyPoint([250, 50]);
  await key("Escape");
  assert.deepEqual(ring(), rectangle);
  assert(button("Done"));
  for (const x of [250, 275]) {
    modifyPoint([x, 50]);
    interaction(Modify).dispatchEvent("modifyend");
    await update();
  }
  await click("Undo");
  assert.equal(ring()[1][0], 250);
  await click("Undo");
  assert.deepEqual(ring(), rectangle);
  await key("Escape");
  await click("Draw another");
  const snap = interaction(Snap);
  const pointer = (x, y) =>
    snap.handleEvent({
      type: "pointermove",
      map,
      pixel: [x, -y],
      coordinate: [x, y],
      originalEvent: new window.PointerEvent("pointermove"),
    });
  pointer(50, 50);
  assert.match(overlayFeature("snap-indicator").get("target"), /Point · Layer 1/);
  pointer(110, 50);
  assert.match(overlayFeature("snap-indicator").get("target"), /Edge · Layer 1/);
  pointer(500, 400);
  assert(!overlayFeature("snap-indicator"));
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
  await click("Rename North Island");
  const rename = document.querySelector('input[aria-label="Rename North Island"]');
  rename.value = "Island";
  rename.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  await update();
  assert(button("Island"));
  await click("Undo");
  await click("Lock Layer 1");
  assert(!button("Rename North Island"));
  assert(button("Region").disabled);
  assert(button("Add drawing layer"));
  await click("Snap settings");
  const snapReference = document.querySelector('input[aria-label="Snap to Layer 1"]');
  assert(snapReference && !snapReference.checked);
  snapReference.click();
  await update();
  assert(snapReference.checked);
  await click("Unlock Layer 1");
  assert(!document.querySelector('input[aria-label="Snap to Layer 1"]'));
  await click("Snap settings");
  await click("Hide Layer 1");
  assert(button("Region").disabled);
  assert(button("North Island").disabled);
  const shapeSearch = document.querySelector('[aria-label="Search map features"]');
  shapeSearch.focus();
  shapeSearch.value = "North Island";
  shapeSearch.dispatchEvent(new window.Event("input", { bubbles: true }));
  await update();
  assert(document.querySelector(".map-search-results button").disabled);
  shapeSearch.blur();
  await click("Show Layer 1");
  const count = document.querySelectorAll(".layer-card").length;
  await click("Add drawing layer");
  assert.equal(document.querySelectorAll(".layer-card").length, count + 1);
  assert.match(document.querySelector('.layer-card.active .layer-name[aria-pressed="true"]').textContent, /Layer 2/);
  await click("Customize Layer 2");
  await click("Snap settings");
  assert.equal(button("Customize Layer 2").getAttribute("aria-expanded"), "false");
  await key("Escape");
  assert.equal(document.activeElement, button("Snap settings"));
  await click("Line");
  await click("Snap on");
  assert(!interaction(Snap));
  await click("Undo");
  assert(interaction(Snap));
  assert(button("Snap on"));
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
  const route = selected();
  const routeId = route.getId();
  await change(document.querySelector('[aria-label="Shape stroke"]'), "#8456dd");
  await click("North Island");
  const island = selected();
  const islandId = island.getId();
  await change(document.querySelector('[aria-label="Shape fill"]'), "#449944");
  const hitTest = map.forEachFeatureAtPixel;
  map.forEachFeatureAtPixel = (_, visit) => {
    visit(island);
    visit(route);
    visit(island);
  };
  await singleClick([50, 70]);
  map.forEachFeatureAtPixel = hitTest;
  const underneath = document.querySelector('[aria-label="Select underneath"]');
  assert.equal(underneath.options.length, 3);
  assert.match(underneath.options[1].textContent, /North Island · Layer 1/);
  await change(underneath, routeId);
  assert.equal(selected().getId(), routeId);
  button("North Island").dispatchEvent(new window.MouseEvent("click", { bubbles: true, shiftKey: true }));
  await update();
  assert.match(document.body.textContent, /Stroke · Mixed/);
  assert.match(document.body.textContent, /Mixed layers/);
  await change(document.querySelector('[aria-label="Shape stroke"]'), "#112233");
  assert.equal(island.get("daenaStyle").fill, "#449944");
  assert.equal(island.get("daenaStyle").stroke, "#112233");
  assert.equal(route.get("daenaStyle").stroke, "#112233");
  await click("Undo");
  assert.equal(route.get("daenaStyle").stroke, "#8456dd");
  assert.equal(island.get("daenaStyle").stroke, undefined);
  const targetCard = button("North Island").closest(".layer-card");
  document.elementFromPoint = () => targetCard;
  await drag(button("North Island").parentElement.querySelector(".grip"), 0, 0, 20, 50);
  assert.match(shapes.textContent, /Shapes \(2\)/);
  assert.deepEqual(
    new Set(
      interaction(Select)
        .getFeatures()
        .getArray()
        .map((f) => f.getId()),
    ),
    new Set([routeId, islandId]),
  );
  await click("Undo");
  assert.notEqual(route.get("daenaLayerId"), island.get("daenaLayerId"));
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
    assert.match(document.querySelector(".feature-inspector").textContent, /Polygon · 3 vertices/);
    await click("Back to canvas");
    assert.equal(document.querySelectorAll(".ol-viewport").length, 0);
  };
  await click("Select Map 1");
  await drawIsland(50);
  const board = document.querySelector('[aria-label="Canvas frames"]');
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
  const activeView = () => renderers.get(document.querySelector(".live-frame .ol-viewport")).getView();
  await click("Zoom map in");
  const zoomBeforeUndo = activeView().getZoom();
  await click("Undo");
  assert.equal(activeView().getZoom(), zoomBeforeUndo, "undo should preserve the frame view");
  await click("Back to canvas");
  assert.equal(document.querySelectorAll(".paper path").length, 1);
  await click("Edit map");
  await click("Zoom map in");
  const zoomBeforeRedo = activeView().getZoom();
  await click("Redo");
  assert.equal(activeView().getZoom(), zoomBeforeRedo, "redo should preserve the frame view");
  await click("Back to canvas");
  // Shift-selection and dragging use one layout entry. Snapping uses screen pixels.
  const shiftClick = async (label) => {
    button(label).dispatchEvent(new window.MouseEvent("click", { bubbles: true, shiftKey: true }));
    await update();
  };
  const frameElement = (name) => button("Select " + name).closest(".frame");
  const beforeMove = () =>
    [frameElement("Map 1"), frameElement("Map 2")].map((node) => [node.style.left, node.style.top]);
  const positions = beforeMove();
  await shiftClick("Select Map 2");
  assert.equal(document.querySelectorAll(".frame.active").length, 2);
  // Capture the page drawing calls without requiring a GPU in the DOM fixture.
  globalThis.CanvasPattern ??= class {};
  globalThis.CanvasGradient ??= class {};
  const operations = [];
  const context = new Proxy(
    {
      measureText: (text) => ({ width: text.length * 6 }),
      getImageData: (x, y, width, height) => ({ width, height }),
    },
    { get: (target, key) => target[key] ?? ((...args) => operations.push([key, ...args])) },
  );
  const nativeContext = window.HTMLCanvasElement.prototype.getContext;
  // OpenLayers also creates a separate canvas for marker symbols.
  window.HTMLCanvasElement.prototype.getContext = function () {
    return new Proxy({ canvas: this }, { get: (obj, k) => obj[k] ?? (() => {}) });
  };
  const mockPage = () => {
    const page = document.querySelector('canvas[aria-label="Map sheet preview"]');
    page.getContext = () => context;
    return page;
  };
  const waitForPage = async () => {
    for (let i = 0; i < 100 && button("Export PNG")?.disabled; i++) await update();
    assert(!button("Export PNG")?.disabled, document.querySelector("dialog")?.textContent);
  };
  assert.deepEqual(scaleBar(descriptor.coordinateSpace, 1), { width: 100, label: "100 px" });
  assert.deepEqual(scaleBar({ kind: "world", units: { metresPerUnit: 25 } }, 1), { width: 80, label: "2 km" });
  assert.deepEqual(scaleBar({ kind: "geographic" }, 0.12), { width: 10 / 0.12, label: "10°" });
  await click("Export");
  assert.equal(session.current.pendingTask(), "canvas export");
  const sheet = mockPage();
  assert(button("Export PNG").disabled);
  await waitForPage();
  assert.deepEqual([sheet.width, sheet.height], [3508, 2480]);
  assert.equal(operations.filter(([name]) => name === "clip").length, 2);
  assert.equal(operations.filter(([name]) => name === "fill").length, 2, "both unsaved polygons rendered");
  const exportTitle = document.querySelector('[aria-label="Title for Map 1"]');
  exportTitle.value = "Headland";
  exportTitle.dispatchEvent(new window.Event("input", { bubbles: true }));
  await update();
  assert(button("Export PNG").disabled, "a changed sheet invalidates the preview");
  const [orientation, , format] = document.querySelectorAll("dialog select");
  await change(orientation, "portrait");
  await waitForPage();
  assert.deepEqual([sheet.width, sheet.height], [2480, 3508]);
  assert(operations.some(([op, label]) => op === "fillText" && label === "Headland"));
  const exported = [];
  project.exportMapCanvas = async (pixels, format) => {
    exported.push([pixels.width, pixels.height, format]);
    return format === "pdf";
  };
  await click("Export PNG");
  assert.match(document.querySelector("dialog footer").textContent, /cancelled/);
  await change(format, "pdf");
  await click("Export PDF");
  assert.deepEqual(exported, [
    [2480, 3508, "png"],
    [2480, 3508, "pdf"],
  ]);
  await click("Clear");
  assert(button("Export PDF").disabled);
  document.querySelector("dialog").dispatchEvent(new window.Event("cancel", { cancelable: true }));
  await update();
  assert.equal(session.current.pendingTask(), null);
  assert.deepEqual(beforeMove(), positions);
  assert.equal(document.querySelectorAll(".frame.active").length, 2);
  assert(button("Distribute horizontally").disabled);
  await click("Align bottom");
  assert.equal(frameElement("Map 1").style.top, "80px");
  await click("Undo layout");
  assert.deepEqual(beforeMove(), positions);
  await drag(paper, 0, 0, 30, 15);
  assert.equal(frameElement("Map 1").style.left, "30px");
  assert.equal(frameElement("Map 2").style.left, "734px");
  await click("Undo layout");
  assert.deepEqual(beforeMove(), positions);
  await click("Select Map 2");
  const movePointer = (type, altKey = false) =>
    paper.dispatchEvent(
      new window.PointerEvent(type, {
        bubbles: true,
        pointerId: 2,
        button: 0,
        altKey,
        clientX: type === "pointerdown" ? 0 : -60,
        clientY: type === "pointerdown" ? 0 : 4,
      }),
    );
  movePointer("pointerdown");
  movePointer("pointermove");
  await update();
  assert.equal(document.querySelectorAll(".guide").length, 2);
  assert.equal(frameElement("Map 2").style.left, "640px");
  movePointer("pointermove", true);
  await update();
  assert.equal(document.querySelectorAll(".guide").length, 0);
  assert.equal(frameElement("Map 2").style.left, "644px");
  movePointer("pointerup");
  await update();
  assert.equal(frameElement("Map 2").style.left, "640px");
  await click("Undo layout");
  assert.deepEqual(beforeMove(), positions);
  await click("Snap frames");
  await drag(paper, 0, 0, -60, 4);
  assert.equal(frameElement("Map 2").style.left, "644px");
  await click("Undo layout");
  await click("Snap frames");
  const boxes = [0, 260, 700].map((x, i) => ({
    x,
    y: x,
    id: String(i),
    mapId: "map" + i,
    width: 120 + i * 20,
    height: 120,
  }));
  const all = boxes.map((b) => b.id);
  assert.deepEqual(
    arrange(boxes, all, "x", "distribute").map((b) => b.x),
    [0, 340, 700],
  );
  assert.deepEqual(
    arrange(boxes, all, "y", "distribute").map((b) => b.y),
    [0, 350, 700],
  );
  assert.deepEqual(
    arrange(boxes, all, "x", "center").map((b) => b.x),
    [370, 360, 350],
  );
  assert.deepEqual(
    arrange(boxes, all, "y", "end").map((b) => b.y),
    [700, 700, 700],
  );
  assert.deepEqual(translateGroup([{ ...boxes[0], x: 9999999 }, boxes[1]], 10, 15), { x: 1, y: 15 });
  assert.equal(snapFrame({ ...boxes[0], width: 256 }, [boxes[1]], 2, "resize").rect.width, 256);
  assert.equal(snapFrame({ ...boxes[0], width: 256 }, [boxes[1]], 1, "resize").rect.width, 260);
  assert.equal(snapFrame({ ...boxes[0], x: 263 }, [boxes[1]], 1, "draw", { x: true }).rect.width, 123);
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
  assert.deepEqual(
    [...document.querySelectorAll(".row-name small")].map((row) => row.textContent.trim()),
    ["Linked map", "Linked map"],
    "newly saved frames must drop the draft editor's unsaved label",
  );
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
  // A refresh during a source read must not make the old preview exportable.
  const readSource = project.readAssetBytes;
  let resume;
  project.readAssetBytes = (id) =>
    new Promise((resolve) => {
      resume = () => resolve(readSource(id));
    });
  await click("Export");
  mockPage();
  for (let i = 0; i < 100 && !resume; i++) await update();
  assert(resume);
  project.readAssetBytes = readSource;
  session.current.refreshFrame(first.id);
  await update();
  resume();
  await update();
  assert(button("Export PNG").disabled);
  await waitForPage();
  await click("Close");
  assert(!session.current.isDirty());
  const many = {
    ...first,
    layers: first.layers.layers,
    collection: {
      type: "FeatureCollection",
      features: Array.from({ length: 501 }, (_, i) => ({ ...first.collection.features[0], id: String(i) })),
    },
  };
  const sourceFrame = { load: async () => many, name: "Full map" };
  const buffer = { getContext: () => context };
  const signal = new AbortController().signal;
  operations.length = 0;
  await paintSheet(buffer, [sourceFrame], { title: "", legends: true }, signal);
  assert.equal(operations.filter(([name]) => name === "fill").length, 501, "no board thumbnail limit");
  await assert.rejects(paintSheet(buffer, Array(5).fill(sourceFrame), {}, signal), /one to four/);
  await assert.rejects(paintSheet(buffer, [{ ...sourceFrame, unavailable: true }], {}, signal), /available frames/);
  window.HTMLCanvasElement.prototype.getContext = nativeContext;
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
  await click("Add drawing layer");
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
  const previewVectors = project.previewCanvasFile;
  project.previewCanvasFile = async () => ({
    kind: "image",
    name: "Fit.png",
    width: 3024,
    height: 1964,
    image: { id: crypto.randomUUID(), mimeType: "image/png", data: "AA==" },
  });
  await click("Import here");
  const number = document.querySelector("dialog .numbers input");
  const exact = Number(number.title);
  assert.ok(exact > 0 && exact < 1);
  assert.equal(Number(number.value), Number(exact.toPrecision(6)));
  number.focus();
  await update();
  assert.equal(Number(number.value), exact);
  number.blur();
  await update();
  assert.equal(Number(number.title), exact, "tabbing out must not change the fitted scale");
  await modalClick("Cancel");
  project.previewCanvasFile = previewVectors;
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
  assert.deepEqual(
    [...document.querySelectorAll(".row-name small")].map((row) => row.textContent.trim()),
    ["Linked map", "Linked · Unsaved"],
    "only the linked map with a pending layer edit should be marked unsaved",
  );
  await unmount(app);

  // Copy unsaved shapes into a linked frame. Cancellation leaves the source selected.
  app = mount(Canvas, { target: document.body, props: { ...props, canvas } });
  await update();
  await session.current.focusFrame({ mapEntityId: first.id, featureId: first.collection.features[0].id });
  await update();
  const sourceId = selected().getId();
  await change(visibleEditor().querySelector('[aria-label="Shape name"]'), "Island");
  await change(visibleEditor().querySelector('[aria-label="Shape fill"]'), "#335577");
  await click("Copy to frame…");
  const destination = () => document.querySelector('dialog [aria-label="Copy destination"]');
  assert.equal(destination().value, second.id);
  assert.match(document.querySelector("dialog").textContent, /Lore links stay/);
  await modalClick("Cancel");
  assert.equal(selected().getId(), sourceId);
  await click("Copy to frame…");
  const offset = document.querySelectorAll("dialog input[type=number]")[1];
  offset.value = "99999";
  offset.dispatchEvent(new window.Event("input", { bubbles: true }));
  await update();
  assert(button("Copy into frame").disabled);
  await modalClick("Keep coordinates");
  await modalClick("Copy into frame");
  assert.equal(document.querySelectorAll(".ol-viewport").length, 1);
  assert.match(visibleEditor().textContent, /Map 2/);
  const copyId = selected().getId();
  assert.notEqual(copyId, sourceId);
  assert.notEqual(selected().get("daenaLayerId"), first.layers.layers[0].id);
  assert.equal(selected().get("daenaStyle").fill, "#335577");
  assert.equal(selected().get("name"), "Island");
  await change(visibleEditor().querySelector('[aria-label="Shape name"]'), "Edited copy");
  await click("Undo");
  await click("Undo");
  assert.equal(visibleEditor().querySelectorAll(".layer-card").length, 1);
  await click("Redo");
  assert.equal(visibleEditor().querySelectorAll(".layer-card").length, 2);
  await click("Redo");
  await session.current.focusFrame({ mapEntityId: first.id, featureId: sourceId });
  await update();
  assert.equal(selected().get("name"), "Island");
  await click("Copy Drawing 1 to frame");
  await change(destination(), "");
  await modalClick("Create independent frame");
  assert.match(visibleEditor().textContent, /Map 1 copy/);
  assert.notEqual(selected().getId(), sourceId);
  assert.notEqual(selected().getId(), copyId);
  assert.equal(selected().get("name"), "Island");
  await click("Back to canvas");
  assert.equal(document.querySelectorAll(".paper").length, 3);
  await drag(button("Select Map 1 copy"), 0, 0, 120, 40);
  const map2Left = () => parseFloat(frameElement("Map 2").style.left);
  const priorLeft = map2Left();
  await shiftClick("Select Map 1");
  await shiftClick("Select Map 2");
  assert(!button("Distribute horizontally").disabled);
  await click("Align top");
  await click("Distribute horizontally");
  assert.equal(map2Left(), priorLeft + 60);
  await click("Undo layout");
  assert.equal(map2Left(), priorLeft);
  await click("Save canvas and new maps");
  assert.equal(moved.newMaps.length, 1, "existing map edits keep their own save scope");
  const separate = moved.newMaps[0];
  assert.notEqual(separate.id, first.id);
  assert.notEqual(separate.descriptor.sourceAssetId, first.descriptor.sourceAssetId);
  assert.deepEqual(separate.descriptor.coordinateSpace, first.descriptor.coordinateSpace);
  assert.deepEqual(separate.collection.features[0].geometry, first.collection.features[0].geometry);
  assert.equal(separate.collection.features[0].properties.daena.name, "Island");
  assert.equal(session.current.isDirty(), true);
  await unmount(app);

  // Multi-layer copies keep holes, overrides, custom data and layer style independent.
  const sourceDoc = {
    descriptor: first.descriptor,
    layers: [...first.layers.layers, ...second.layers.layers],
    collection: { type: "FeatureCollection", features: [...first.collection.features, ...second.collection.features] },
  };
  const localSource = structuredClone(sourceDoc);
  localSource.layers[0].style.fill = "#abcd12";
  localSource.collection.features[0].geometry.coordinates.push([
    [110, 70],
    [130, 70],
    [120, 100],
    [110, 70],
  ]);
  localSource.collection.features[0].properties.daena.custom = { city: "Harbour" };
  const file = frameCopy(
    "Source",
    localSource,
    localSource.collection.features.map((f) => f.id),
  );
  const plan = await prepareImport(file, sourceDoc, sourceDoc.descriptor.coordinateSpace, identity, false, 1);
  const result = plan.command.apply(sourceDoc);
  assert.equal(result.layers.length, 4);
  assert.equal(result.collection.features.length, 4);
  const copied = result.collection.features.find((f) => f.properties.daena.custom?.city);
  assert.equal(copied.geometry.coordinates.length, 2);
  assert.equal(result.layers[2].style.fill, "#abcd12");
  assert.equal(result.layers[2].name, "Drawing 1 copy");
  assert.equal(result.layers[3].name, "Drawing 1 copy 2");
  const flipped = await prepareImport(
    file,
    sourceDoc,
    sourceDoc.descriptor.coordinateSpace,
    { scale: 0.5, x: 10, y: 250, flip: true },
    true,
    1,
  );
  const lockedCopy = flipped.command.apply(sourceDoc);
  assert.equal(lockedCopy.layers[2].locked, true);
  assert.equal(flipped.copiedIds, undefined);
  assert.deepEqual(
    lockedCopy.collection.features.find((f) => f.properties.daena.custom?.city).geometry.coordinates[1][0],
    [65, 215],
  );
  result.layers[2].style.fill = "#abcdef";
  copied.properties.daena.custom.city = "Copy";
  assert.equal(localSource.layers[0].style.fill, "#abcd12");
  assert.equal(localSource.collection.features[0].properties.daena.custom.city, "Harbour");
  assert.deepEqual(plan.command.invert(sourceDoc).apply(result), sourceDoc);
  const geographic = {
    ...sourceDoc,
    descriptor: {
      ...first.descriptor,
      coordinateSpace: { kind: "geographic", projection: "EPSG:4326", extent: [-180, -90, 180, 90], wrapX: false },
    },
  };
  await assert.rejects(
    prepareImport(file, geographic, geographic.descriptor.coordinateSpace, identity, false, 1),
    /geographic destination/,
  );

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
  search.value = "missing";
  search.dispatchEvent(new window.Event("input", { bubbles: true }));
  await update();
  await modalClick("Clear search");
  assert.equal(search.value, "");
  assert(button("Place Map 2"));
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
  await click("Add drawing layer");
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
  let chooseFile;
  let readFile;
  project.pickCanvasFile = () => new Promise((resolve) => (chooseFile = resolve));
  project.previewCanvasFile = () => new Promise((resolve) => (readFile = resolve));
  await click("Import file");
  assert.doesNotMatch(document.body.textContent, /Reading map file/);
  chooseFile("Districts.geojson");
  await update();
  assert.match(document.body.textContent, /Reading map file/);
  readFile(vectorFile());
  await update();
  await modalClick("Cancel");
  assert.equal(session.current.isDirty(), false);
  project.pickCanvasFile = async () => "Districts.geojson";
  project.previewCanvasFile = async () => vectorFile();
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
