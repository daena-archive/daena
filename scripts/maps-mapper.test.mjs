import { NativeVectorSession } from "../src/lib/maps/native-vector/session.ts";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { physicalContract } from "../src/lib/project/physical-contract.ts";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/maps-mapper");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: { entry: resolve(root, "scripts/maps-mapper-entry.ts"), formats: ["es"], fileName: () => "mapper.js" },
  },
});
const window = new Window();
const { document } = window;
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
let failPaint = false;
let volcanoMarkers = 0;
window.HTMLCanvasElement.prototype.getContext = function () {
  if (failPaint) return null;
  return {
    canvas: this,
    createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }),
    putImageData() {},
    beginPath() {},
    moveTo() {},
    lineTo() {},
    closePath() {},
    fill() {
      volcanoMarkers++;
    },
    stroke() {},
  };
};
const { mount, unmount, flushSync, PhysicalMapEditor, ImageLayer, OlMap, View } = await import(
  pathToFileURL(resolve(outDir, "mapper.js")).href
);
// happy-dom has no layout. Supply the frame event only after OL has a loaded canvas.
let map;
const viewport = OlMap.prototype.getViewport;
OlMap.prototype.getViewport = function () {
  map = this;
  return viewport.call(this);
};
let fits = 0;
const fit = View.prototype.fit;
View.prototype.fit = function (...args) {
  fits++;
  return fit.apply(this, args);
};
const once = ImageLayer.prototype.onceInternal;
let holdFrame = true,
  frame;
ImageLayer.prototype.onceInternal = function (type, handler) {
  const key = once.call(this, type, handler);
  if (type === "postrender") {
    const source = this.getSource();
    const image = source.getImage([-180, -90, 180, 90], 1, 1, source.getProjection());
    assert(image.getImage() instanceof window.HTMLCanvasElement);
    frame = () => this.dispatchEvent("postrender");
    if (!holdFrame) queueMicrotask(frame);
  }
  return key;
};
const generated = [],
  released = [],
  accepted = [],
  created = [];
let start, climate, save, receipt, readDraft;
let ttl = 900000;
let immediate = false;
let mismatchedGrid = false;
const done = (jobId) => ({
  jobId,
  state: "completed",
  physicalIdentity: "world-" + jobId,
  actualLandFractionPpm: 427500,
});
mockIPC(async (command, args) => {
  switch (command) {
    case "project_physical_generate": {
      const jobId = "job-" + generated.push(structuredClone(args.input));
      if (immediate) return done(jobId);
      if (start) await start.promise;
      return { jobId, state: "running", stage: "Terrain" };
    }
    case "project_physical_status":
      return done(args.jobId);
    case "project_physical_preview":
      assert.fail("a raster preview should not fetch hidden GeoJSON");
    case "project_physical_hydrology":
      return {
        ...physicalContract.hydrology,
        width: 2,
        height: 1,
        waterLevelMm: [0, 240000],
        bathymetryMm: [1200000, 0],
        islandId: [0xffff_ffff, 7],
        iceCells: [false, false],
      };
    case "project_physical_climate":
      if (climate) await climate.promise;
      return {
        ...physicalContract.climate,
        width: 2,
        height: mismatchedGrid ? 2 : 1,
        biomeLegend: [
          { id: 5, name: "perennial sea ice", fill: "#eeeeee" },
          { id: 19, name: "Grassland", fill: "#679544" },
        ],
        biomeClass: [5, 19],
        temperatureCentiC: [-1000, 1500],
        temperatureNhSummerCentiC: [-500, 2240],
        temperatureNhWinterCentiC: [-2000, 740],
        precipitationMmPerYear: [100, 1200],
        precipitationNhSummerMm: [20, 920],
        precipitationNhWinterMm: [80, 280],
        windEastMilli: [0, 1300],
        windNorthMilli: [0, 0],
        windEastNhSummerMilli: [0, 1000],
        windNorthNhSummerMilli: [0, 0],
        aridityPpm: [0, 520000],
        stormSuitabilityPpm: [150000, 0],
        stormTrackPpm: [27000, 4000],
        stormIntensityPpm: [45000, 0],
        windEastNhWinterMilli: [0, 3200],
        windNorthNhWinterMilli: [0, 0],
      };
    case "project_physical_hazards":
      return {
        ...physicalContract.hazards,
        metrics: { ...physicalContract.hazards.metrics, volcanicSourceCount: 1 },
        earthquakeHazardPpm: [0, 10000],
        volcanicHazardPpm: [0, 20000],
      };
    case "project_physical_preview_loaded":
      return ttl;
    case "project_physical_cancel":
      assert.equal(args.discard, true);
      released.push(args.jobId);
      return done(args.jobId);
    case "project_physical_accept":
      accepted.push(args);
      return save.promise;
    case "project_physical_receipt":
      assert.equal(args.requestId, accepted.at(-1).requestId);
      return receipt();
    default:
      throw Error(command);
  }
});
const query = (s) => document.querySelector(s);
const button = (text) =>
  [...document.querySelectorAll("button")].find((b) => b.textContent.trim().replace(/\s+/g, " ") === text);
const click = (text) => {
  const b = button(text);
  assert(b && !b.disabled, "enabled " + text);
  b.click();
  flushSync();
};
const field = (label) =>
  [...document.querySelectorAll("label")]
    .find((l) => l.textContent.trim().startsWith(label))
    .querySelector("input,select");
function edit(label, value) {
  const input = field(label);
  input.value = String(value);
  // happy-dom does not match a selected option via :checked, as Svelte expects.
  if (input.tagName === "SELECT" && !input.querySelector(":checked")) {
    const original = input.querySelector.bind(input);
    input.querySelector = (selector) =>
      selector === ":checked" ? input.options[input.selectedIndex] : original(selector);
  }
  input.dispatchEvent(new window.Event(input.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
  flushSync();
}
const wait = async (predicate) => {
  for (let n = 0; n < 160; n++) {
    await new Promise((resolve) => setTimeout(resolve, 5));
    flushSync();
    if (predicate()) return;
  }
  assert.fail("Timed out: " + document.body.textContent.slice(-500));
};
const ready = () => wait(() => button("Review map…")?.disabled === false);
const caption = () => query(".physical-status-progress").textContent;
const session = new NativeVectorSession();
const mountEditor = () =>
  mount(PhysicalMapEditor, {
    target: document.body,
    props: {
      session,
      registerDraft: (read) => {
        readDraft = read;
        return () => (readDraft = null);
      },
      oncreated: (entity) => created.push(entity),
    },
  });
const editor = mountEditor();
flushSync();
assert(!button("Review map…"));
assert(!query(".physical-map-help"));
assert(query(".physical-statusbar").hidden);
assert.equal(field("World preset").selectedOptions[0].textContent, "Earth-like");
assert(!button("Create map"));
assert.deepEqual(
  [...document.querySelectorAll(".switcher button")].map((b) => b.textContent.trim()),
  ["World", "Planet"],
);
assert.equal(button("World").getAttribute("aria-pressed"), "true");
edit("Seed", "");
assert(button("Generate preview").disabled);
assert(query('[aria-label="Copy seed"]').disabled);
edit("Seed", 1234);
let copiedSeed;
Object.defineProperty(globalThis.navigator, "clipboard", {
  value: {
    writeText: async (text) => {
      copiedSeed = text;
    },
  },
});
query('[aria-label="Copy seed"]').click();
await wait(() => document.body.textContent.includes("Seed copied"));
assert.equal(copiedSeed, "1234");
edit("World preset", "custom");
edit("Land fraction", 95.1);
assert(button("Generate preview").disabled);
edit("Land fraction", 43);
click("Planet");
assert.equal(field("Year length").value, "365.25");
assert.deepEqual(
  [...document.querySelectorAll(".readouts dd")].map((d) => d.textContent),
  ["1.001 g", "1×", "365.3"],
);
const groups = [...document.querySelectorAll(".groups details")];
assert.deepEqual(
  groups.map((d) => d.querySelector("summary span").firstChild.textContent.trim()),
  ["Day and seasons", "Star and orbit", "Size and gravity", "Atmosphere and ocean"],
);
assert(groups.every((d) => !d.open && d.querySelector("summary small").textContent.trim()));
edit("Ocean salinity", 42.001);
assert(button("Generate preview").disabled);
assert.equal(field("Ocean salinity").getAttribute("aria-invalid"), "true");
assert.match(groups[3].querySelector("summary").textContent, /Check ocean salinity/);
click("World");
click("Check ocean salinity");
await wait(() => document.activeElement === field("Ocean salinity"));
assert(groups[3].open);
edit("Ocean salinity", 39);
edit("Planet", "slow-rotating");
assert(button("Generate preview").disabled);
click("Keep edits");
assert.equal(field("Ocean salinity").value, "39");
edit("Planet", "slow-rotating");
click("Apply preset");
assert.equal(field("Ocean salinity").value, "35");
assert.equal(field("Hours in a day").value, "72");
assert.match(groups[0].textContent, /121.8 local days/);
edit("Planet", "custom");
assert.equal(field("Hours in a day").value, "72");
edit("Planet", "earth-like");
click("Apply preset");
edit("Planet", "high-tilt");
const generate = button("Generate preview");
generate.click();
generate.click();
await wait(() => !!frame);
assert(button("Review map…").disabled);
holdFrame = false;
frame();
await ready();
assert(query(".physical-map-help"));
assert(!query(".physical-statusbar").hidden);
assert.equal(generated.length, 1);
assert.equal(generated[0].settings.targetLandFractionPpm, 430000);
assert.equal(generated[0].settings.planetary.axialTiltMilliDeg, 40000);
assert.equal(readDraft().preview, "job-1");
const initial = caption();
assert.match(query(".coverage").textContent, /Land 42.75%.*Target 43%/);
click("World");
edit("Land fraction", 81);
assert.match(query(".coverage").textContent, /Land 42.75%.*Target 43%/);
assert(button("Review map…").disabled);
click("Restore settings");
click("Planet");
assert.equal(button("Planet").getAttribute("aria-pressed"), "true");
holdFrame = true;
const firstFrame = frame;
assert.equal(field("View").value, "terrain");
assert.equal(fits, 1);
assert(!document.body.textContent.includes("Northern summer"));
failPaint = true;
edit("View", "biome");
assert.equal(field("View").value, "terrain");
assert.equal(frame, firstFrame);
assert(button("Review map…").disabled);
assert.match(query(".physical-statusbar").textContent, /could not be drawn/);
failPaint = false;
click("Redraw preview");
assert(button("Review map…").disabled);
assert(!button("Redraw preview"));
const oldFrame = frame;
edit("View", "temperature");
oldFrame();
flushSync();
assert(button("Review map…").disabled);
assert.notEqual(frame, firstFrame);
frame();
holdFrame = false;
await ready();
assert.equal(caption(), initial);
const inspect = (coordinate) => {
  map.dispatchEvent({ type: "singleclick", coordinate });
  flushSync();
  return query(".inspector").textContent;
};
assert.match(inspect([-74, 63]), /63.000°N 74.000°W.*Annual temperature -10.0 °C/s);
click("Details");
assert.match(query(".drawer").textContent, /Ocean · 1200 m deep · perennial sea ice/);
click("Details");
assert.match(inspect([15, -42]), /42.000°S 15.000°E/);
click("Details");
assert.match(query(".drawer").textContent, /Land · 240 m above sea level/);
assert.doesNotMatch(query(".drawer").textContent, /NaN|undefined/);
click("Details");
assert.match(inspect([15, 93]), /42.000°S/);
edit("Season", "winter");
assert.match(query(".inspector").textContent, /Northern winter temperature 7.4 °C/);
edit("View", "precipitation");
assert.equal(field("Season").value, "winter");
assert.match(query(".inspector").textContent, /Northern winter rainfall 280 mm/);
edit("View", "wind");
assert.match(query(".inspector").textContent, /3.2 m.s toward 90°/);
edit("View", "biome");
assert(!document.body.textContent.includes("Northern summer solstice"));
click("Legend");
assert.match(query(".drawer").textContent, /Grassland/);
await wait(() => document.activeElement === query('[aria-label="Close panel"]'));
click("Layers");
assert.match(query(".drawer").textContent, /No inland water is visible/);
for (const name of ["Annual wind streamlines", "Earthquake hazard", "Volcanic hazard", "Volcanoes"]) {
  field(name).click();
  flushSync();
  assert(field(name).checked, name + " " + query(".physical-statusbar").textContent);
}
assert.equal(volcanoMarkers, 1);
click("World stats");
assert.match(query(".drawer").textContent, /Lakes.*Rivers.*Volcanoes/s);
window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
flushSync();
assert(!query(".drawer"));
for (const mode of ["freeze", "storm", "storm-track", "aridity", "terrain"]) {
  edit("View", mode);
  assert(!query(".map-view label:nth-of-type(2)"));
}
await ready();
const geoView = map.getView();
geoView.setCenter([24, 38]);
query('[aria-label="Zoom in"]').click();
const zoom = geoView.getZoom();
edit("View", "temperature");
edit("Season", "summer");
await ready();
assert.match(query(".readout").textContent, /Northern summer temperature 22.4 °C/);
click("Details");
assert.match(query(".drawer").textContent, /Annual wind streamlines · 1.3 m.s/);
click("Details");
assert.deepEqual(geoView.getCenter(), [24, 38]);
assert.equal(geoView.getZoom(), zoom);
edit("Season", "winter");
await ready();
query('[aria-label="Hide settings"]').click();
flushSync();
assert(query(".setup").hidden);
assert(button("Reroll"));
click("Review map…");
assert.deepEqual(geoView.getCenter(), [24, 38]);
assert.equal(geoView.getZoom(), zoom);
assert.equal(fits, 1);
click("Back to preview");
query('[aria-label="Show settings"]').click();
flushSync();
click("Fit world");
assert.equal(fits, 2);
assert.equal(generated.length, 1);
assert.equal(accepted.length, 0);
click("Planet");
for (const [label, value] of [
  ["Seed", 875],
  ["Resolution", "1024"],
  ["Ocean salinity", 25],
  ["Year length", 0],
]) {
  click(["Seed", "Resolution"].includes(label) ? "World" : "Planet");
  const oldValue = field(label).value;
  edit(label, value);
  assert(button("Review map…").disabled);
  assert.equal(caption(), initial);
  click("Restore settings");
  assert.equal(field(label).value, oldValue, label);
  await ready();
}
edit("Ocean salinity", 25);
edit("Ocean salinity", 35);
await ready();
edit("Year length", 0);
edit("Hours in a day", 23.4567);
assert(button("Update preview").disabled);
assert.equal(field("Year length").value, "0");
click("Restore settings");
click("World");
edit("Resolution", "1024");
click("Update preview");
await ready();
assert.equal(generated[1].seed, 1234);
assert.equal(generated[1].settings.resolution, 1024);
assert.equal(generated[1].settings.planetary.axialTiltMilliDeg, 40000);
assert.equal(generated[1].settings.planetary.oceanSalinityMgKg, 35000);
assert(released.includes("job-1"));
assert.match(query(".inspector").textContent, /42.000°S/);
assert.equal(fits, 2);
edit("View", "precipitation");
await ready();
for (let i = 0; i < 2; i++) {
  click("Reroll");
  await ready();
  assert.equal(fits, 3 + i);
  assert.equal(field("View").value, "precipitation");
  assert.equal(field("Season").value, "winter");
  assert(!query(".readout"));
  assert.notEqual(generated.at(-1).seed, generated.at(-2).seed);
  assert.deepEqual(generated.at(-1).settings, generated[1].settings);
}
const good = caption();
inspect([-50, 25]);
start = Promise.withResolvers();
click("Reroll");
click("Cancel generation");
start.resolve();
start = null;
await ready();
assert.equal(caption(), good);
assert(released.includes("job-5"));
assert.match(query(".readout").textContent, /25.000°N 50.000°W/);
query('[aria-label="Clear location"]').click();
flushSync();
assert(!query(".readout"));
query(".viewport").dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
flushSync();
assert(query(".readout"));
climate = Promise.withResolvers();
click("Reroll");
await wait(() => document.body.textContent.includes("Preparing preview"));
assert(button("Review map…").disabled);
click("Cancel generation");
const lateClimate = climate;
climate = null;
await ready();
assert.equal(caption(), good);
climate = Promise.withResolvers();
click("Reroll");
await wait(() => document.body.textContent.includes("Preparing preview"));
assert(field("View").disabled);
lateClimate.resolve();
await new Promise((resolve) => setTimeout(resolve, 0));
assert(button("Review map…").disabled);
climate.reject(Error("Climate unavailable"));
await ready();
climate = null;
assert.equal(caption(), good);
assert(query('[role="alert"]').textContent.includes("Climate unavailable"));
mismatchedGrid = true;
click("Reroll");
await ready();
assert.match(query(".physical-statusbar").textContent, /grids do not match/);
assert.equal(caption(), good);
assert(query(".readout"));
mismatchedGrid = false;
ttl = 120;
click("Reroll");
await ready();
click("Review map…");
await wait(() => button("Regenerate preview"));
assert(!button("Create map"));
assert(button("Review map…").disabled);
ttl = 900000;
click("Regenerate preview");
await ready();
assert.deepEqual(generated.at(-1), generated.at(-2));
inspect([27, -12]);
const review = button("Review map…");
review.click();
review.click();
await wait(() => document.activeElement === field("Map name"));
edit("Map name", "  Thalassa  ");
field("Map name").dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
assert.equal(accepted.length, 0);
window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape" }));
await wait(() => document.activeElement === review);
assert(!button("Create map"));
click("Review map…");
assert.equal(field("Map name").value.trim(), "Thalassa");
click("Back to preview");
click("Review map…");
save = Promise.withResolvers();
receipt = () => null;
const create = button("Create map");
create.click();
create.click();
flushSync();
assert(readDraft().creating);
assert.equal(accepted.length, 1);
assert.equal(accepted[0].jobId, readDraft().preview);
assert.equal(accepted[0].name, "Thalassa");
save.reject(Error("Write failed"));
await wait(() => button("Create map") && !button("Create map").disabled);
assert.equal(field("Map name").value.trim(), "Thalassa");
save = Promise.withResolvers();
receipt = () => {
  throw Error("Offline");
};
click("Create map");
save.reject(Error("Response lost"));
await wait(() => button("Check creation"));
assert(button("Back to preview").disabled);
receipt = () => ({ physicalIdentity: "world-" + accepted.at(-1).jobId, entity: { id: "saved" } });
click("Check creation");
await wait(() => created.length === 1);
assert.equal(accepted.length, 2);
assert.deepEqual(created, [{ id: "saved" }]);
assert.deepEqual(session.takePreviewLocation("saved"), [27, -12]);
assert.equal(session.takePreviewLocation("saved"), null);
await unmount(editor);
assert.equal(readDraft, null);
const other = mountEditor();
flushSync();
click("Generate preview");
await ready();
const last = readDraft().preview;
start = Promise.withResolvers();
click("Reroll");
const late = "job-" + generated.length;
await unmount(other);
start.resolve();
await wait(() => released.includes(late));
assert(released.includes(last));
assert.equal(readDraft, null);

start = null;
const next = mountEditor();
flushSync();
assert(!button("Review map…"));
edit("World preset", "frozen");
click("Generate preview");
await ready();
const frozen = readDraft().preview;
click("Review map…");
save = Promise.withResolvers();
click("Create map");
save.resolve({ physicalIdentity: "world-" + frozen, entity: { id: "frozen" } });
await wait(() => created.length === 2);
assert.equal(created[1].id, "frozen");
assert.equal(accepted.at(-1).jobId, frozen);
await unmount(next);

// A never-settled IPC reply must reach the same receipt path as a rejection.
const interrupted = mountEditor();
flushSync();
click("Generate preview");
await ready();
click("Review map…");
const pending = readDraft().preview;
save = Promise.withResolvers();
receipt = () => ({ physicalIdentity: "world-" + pending, entity: { id: "recovered" } });
const originalTimeout = globalThis.setTimeout;
try {
  globalThis.setTimeout = (fn, ms, ...args) => originalTimeout(fn, ms === 30000 ? 1 : ms, ...args);
  click("Create map");
  await wait(() => created.length === 3);
} finally {
  globalThis.setTimeout = originalTimeout;
}
save.resolve({ physicalIdentity: "world-" + pending, entity: { id: "recovered" } });
await new Promise((resolve) => setTimeout(resolve, 0));
assert.equal(accepted.filter((request) => request.jobId === pending).length, 1);
assert.deepEqual(created.slice(2), [{ id: "recovered" }]);
await unmount(interrupted);
// Verify every world preset at both detail levels through the Mapper request boundary.
immediate = true;
const settings = mountEditor();
flushSync();
const previousSaves = accepted.length;
const presets = [
  "earthlike",
  "frozen",
  "hothouse",
  "desert",
  "archipelago",
  "water-world",
  "pangea",
  "shattered",
  "custom",
];
assert.deepEqual(
  Array.from(field("World preset").options, (o) => o.value),
  presets,
);
edit("Seed", 0);
for (const resolution of [512, 1024]) {
  edit("Resolution", resolution);
  for (const preset of presets) {
    edit("World preset", preset);
    const target = resolution === 512 ? 5 : 95;
    if (preset === "custom") edit("Land fraction", target);
    click(readDraft().preview ? "Update preview" : "Generate preview");
    await ready();
    const input = generated.at(-1);
    assert.equal(input.seed, 0);
    assert.equal(input.settings.preset, preset);
    assert.equal(input.settings.resolution, resolution);
    assert.equal(input.settings.targetLandFractionPpm, preset === "custom" ? target * 10000 : 0);
    assert.equal(query(".coverage").textContent.includes("Target"), preset === "custom");
  }
}
edit("World preset", "water-world");
click("Planet");
for (const [preset, label, expected] of [
  ["low-tilt", "Axial tilt", 5],
  ["high-tilt", "Axial tilt", 40],
  ["close-orbit", "Distance", 0.7],
  ["earth-like", "Axial tilt", 23.44],
  ["slow-rotating", "Hours in a day", 72],
]) {
  edit("Planet", preset);
  assert.equal(Number(field(label).value), expected);
}
const physicalInputs = [
  ["Axial tilt", 91, 27.15],
  ["Hours in a day", 1.9, 96],
  ["Star brightness", 0.049, 0.05],
  ["Star brightness", 20.1, 1.25],
  ["Star mass", 0.09, 0.1],
  ["Star mass", 5.1, 0.8],
  ["Distance", 0.09, 0.1],
  ["Distance", 21, 1.1],
  ["Eccentricity", 0.61, 0.15],
  ["Radius", 999, 7100],
  ["Density", 5000.5, 5200],
  ["Retained heat", -26.01, -26],
  ["Retained heat", 50.01, 18.5],
  ["Reflectivity", 81, 36],
  ["Sea-level pressure", 300001, 240000],
  ["Ocean salinity", 35.1234, 40.5],
];
for (const [label, bad, good] of physicalInputs) {
  edit(label, bad);
  assert(button("Update preview").disabled, label);
  assert.equal(field(label).getAttribute("aria-invalid"), "true", label);
  edit(label, good);
  assert(!button("Update preview").disabled, label);
}
for (const days of [10, 40000]) {
  edit("Year length", days);
  assert(button("Update preview").disabled);
  assert.match(query(".groups").textContent, /0\.1 and 20 AU/);
  assert.equal(field("Distance").value, "1.1");
}
edit("Year length", 400);
assert.match(query(".groups").textContent, /100 local days/);
const axis = Math.round(Math.cbrt(0.8 * (400 / 365.25) ** 2) * 1e6);
assert.equal(Number(field("Distance").value), axis / 1e6);
const beforeViews = generated.length;
edit("View", "precipitation");
click("World");
click("Planet");
assert.equal(generated.length, beforeViews);
assert.equal(field("Year length").value, "400");
assert.equal(field("Ocean salinity").value, "40.5");
click("Update preview");
await ready();
const ocean = generated.at(-1).settings;
assert.equal(ocean.preset, "water-world");
assert.equal(ocean.radiusMetres, 7100000);
assert.deepEqual(ocean.planetary, {
  version: 1,
  preset: "custom",
  axialTiltMilliDeg: 27150,
  rotationPeriodSeconds: 345600,
  starLuminosityPpm: 1250000,
  starMassPpm: 800000,
  semiMajorAxisMilliAu: axis,
  eccentricityPpm: 150000,
  radiusMetres: 7100000,
  meanDensityKgM3: 5200,
  retainedHeatCentiC: 1850,
  bondAlbedoPpm: 360000,
  surfacePressurePa: 240000,
  oceanSalinityMgKg: 40500,
});
assert.equal(accepted.length, previousSaves);
await unmount(settings);
clearMocks();
await window.happyDOM.close();
console.log("Mapper preview, cancellation, review and recovery checks passed");
