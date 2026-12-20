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
const { mount, unmount, Editor, NativeVectorSession, OlMap, Draw, Modify, Select, Translate, project } = await import(
  pathToFileURL(resolve(outDir, "drawing.js")).href
);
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
    (node) => node.textContent.trim() === label || node.getAttribute("aria-label") === label,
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
} finally {
  await unmount(app);
  clearMocks();
  await window.happyDOM.close();
}
console.log("Map drawing, shape editing and layer controls passed");
