import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { compile } from "svelte/compiler";
import { traceWind } from "../src/lib/maps/physical/wind-lines.ts";

import {
  classifyPhysicalWater,
  MIN_VISIBLE_INLAND_WATER_CELLS,
  paintPhysicalSurface,
  surfaceWater,
} from "../src/lib/maps/physical/raster.ts";

assert.equal(MIN_VISIBLE_INLAND_WATER_CELLS, 8);
assert.deepEqual(classifyPhysicalWater(0, 0, []), { ocean: new Uint8Array(), inland: new Uint8Array() });

const width = 7;
const height = 4;
const count = width * height;
const bathymetry = Array.from({ length: count }, () => 0);
const lakeCells = Array.from({ length: count }, () => false);
for (let row = 0; row < height; row += 1) {
  bathymetry[row * width] = 1;
  bathymetry[row * width + 1] = 1;
  lakeCells[row * width + 3] = true;
  lakeCells[row * width + 4] = true;
}
lakeCells[6] = true;

const water = classifyPhysicalWater(width, height, bathymetry, lakeCells);
assert.equal(water.ocean.filter(Boolean).length, 8, "the largest connected bathymetry component is ocean");
assert.equal(water.inland.filter(Boolean).length, 8, "bounded lake components remain visible");
assert.equal(water.inland[6], 0, "isolated one-cell sinks stay suppressed");
assert.equal(
  water.ocean.some((value, index) => value && water.inland[index]),
  false,
);

// Cover both sides of a frozen coast and a visible inland basin on the same grid.
let pixels;
const segments = [];
let start;

globalThis.document = {
  createElement: () => ({
    getContext: () => ({
      beginPath() {},
      moveTo(x, y) {
        start = [x, y];
      },
      lineTo(x, y) {
        segments.push({ from: start, to: [x, y], width: this.lineWidth });
        start = [x, y];
      },
      stroke() {},
      createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4) }),
      putImageData: (image) => {
        pixels = image.data;
      },
    }),
  }),
};
const surface = {
  width,
  height,
  bathymetryMm: bathymetry,
  lakeCells,
  waterLevelMm: Array(count).fill(0),
  seaLevelMm: 0,
  hillshadePpm: Array(count).fill(1_000_000),
  iceCells: bathymetry.map((_, i) => i % width === 0 || i % width === 2),
};
const colour = (x) => Array.from(pixels.slice(x * 4, x * 4 + 3));
paintPhysicalSurface(surface, { water });
assert.deepEqual(colour(0), colour(2));
assert(colour(0).every((channel) => channel >= 240));
assert.deepEqual(colour(3), [42, 132, 138]);
paintPhysicalSurface(surface, { iceVisible: false, lakesVisible: false });
assert.deepEqual(colour(0), colour(1));
assert.deepEqual(colour(2), colour(3));
assert.notDeepEqual(colour(0), colour(2));
// Canonical ocean and lake cells can disagree with interpolated elevation.
const sampled = {
  ...surface,
  islandId: Array.from({ length: count }, (_, i) => ([0, 2, 6].includes(i % width) ? 0xffff_ffff : 7)),
  iceCells: Array(count).fill(false),
};
const biomes = Array.from({ length: count }, (_, i) => [4, 10, 5, 7, 8, 19, 1][i % width]);
const classified = surfaceWater(sampled, biomes);
assert.deepEqual(Array.from(classified.ocean.slice(0, width)), [1, 0, 1, 0, 0, 0, 1]);
assert.deepEqual(Array.from(classified.inland.slice(0, width)), [0, 0, 0, 1, 0, 0, 0], "a salt flat stays dry");
paintPhysicalSurface(sampled, { climateBiomeClass: biomes });
assert.deepEqual(colour(0), [148, 197, 220]);
assert(colour(2).every((channel) => channel >= 240));
assert.notDeepEqual(colour(3), colour(4));
const fills = Array.from({ length: 26 }, (_, i) => [i, 0, 255 - i]);
paintPhysicalSurface(sampled, { climateOverlay: "biome", climateBiomeClass: biomes, climateBiomeFill: fills });
for (let x = 0; x < width; x++)
  assert.deepEqual(colour(x), fills[biomes[x]], "biome legend covers sea, ice and inland water");

// The same reference stroke is checked in the Rust projection tests.
const fixture = new URL("../crates/daena-atlas/tests/fixtures/streamlines.json", import.meta.url);
for (const { eastMilli, runs } of JSON.parse(readFileSync(fixture, "utf8"))) {
  const result = [];
  traceWind(
    1024,
    512,
    () => [eastMilli, 0],
    (line, width) => {
      const [x, y] = line[0];
      const end = line.at(-1)[0];
      if (y === 12 && Math.min(x, end) >= 104 && Math.max(x, end) <= 176) result.push([x, end, width]);
    },
  );
  assert.deepEqual(result, runs);
}

// North blows east, south blows west. Inspect the streamlines in screen coordinates.
const winds = { ...surface, width: 256, height: 128 };
const east = Array.from({ length: 256 * 128 }, (_, i) => (i < 256 * 64 ? -1000 : 1000));
for (const options of [
  { windsVisible: true, climateWindEastMilli: east },
  { climateOverlay: "wind-nh-summer", climateWindEastNhSummerMilli: east },
  { climateOverlay: "wind-nh-winter", climateWindEastNhWinterMilli: east },
]) {
  segments.length = 0;
  paintPhysicalSurface(winds, options);
  assert(segments.length > 0);
  for (let j = 0; j < segments.length; j++) {
    const { from, to } = segments[j];
    assert.equal(to[0] > from[0], from[1] < 64, "wind segments agree with the sampled hemisphere");
  }
}
delete globalThis.document;

const root = resolve(import.meta.dirname, "..");
for (const path of [
  "src/lib/maps/physical/PhysicalMapEditor.svelte",
  "src/lib/maps/physical/PhysicalWorldView.svelte",
]) {
  const source = readFileSync(resolve(root, path), "utf8");
  compile(source, { filename: resolve(root, path), css: "injected" });
  assert.doesNotMatch(source, /https?:\/\//i, `${path} must not embed remote resources`);
}

const editor = readFileSync(resolve(root, "src/lib/maps/physical/PhysicalMapEditor.svelte"), "utf8");
assert.match(editor, /targetLandFractionPpm:/);
assert.match(editor, /worldPreset === "custom"/);
assert.match(editor, /resolution === "1024" \? 1024 : 512/);
assert.doesNotMatch(editor, /retryIndex|evolutionPreset|tectonicStyle/);
const raster = readFileSync(resolve(root, "src/lib/maps/physical/raster.ts"), "utf8");
assert.match(raster, /const fillWind = isWindOverlay/);
assert.match(raster, /const lineWind = windLineMode/);
assert.match(raster, /function sampleWind/);
assert.doesNotMatch(raster, /sampleCurrent|currentsVisible|humidityTint/);
assert.match(raster, /function precipitationTint/);
assert.match(raster, /function aridityTint/);
assert.match(raster, /function biomeTint/);
assert.match(raster, /function stormTint/);
assert.match(raster, /function hazardTint/);
assert.match(raster, /paintVolcanicSources/);
assert.match(raster, /climateStormSuitabilityPpm/);
assert.doesNotMatch(raster, /Math\.max\(options\.climateStormSuitabilityPpm/);
// Exercise view switches and layers in the mounted Mapper check.
const stats = readFileSync(resolve(root, "src/lib/maps/physical/MapperStats.svelte"), "utf8");
assert.match(stats, /meanLandAridityPpm/);
assert.match(stats, /dominantLandBiome/);
assert.match(stats, /hazardStats/);
assert.match(stats, /hydrologyStats/);

console.log("physical surface behavior and component checks passed");
