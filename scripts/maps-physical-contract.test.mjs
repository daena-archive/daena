import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { physicalContract } from "../src/lib/project/physical-contract.ts";
import { planetaryFromPreset, surfaceGravityMilliG, validatePlanetary } from "../src/lib/maps/physical/planetary.ts";

const planet = planetaryFromPreset("high-tilt");
assert.equal(planet.surfacePressurePa, 101_325);
assert.equal(planet.oceanSalinityMgKg, 35_000);
for (const oceanSalinityMgKg of [0, 7_625, 42_000]) {
  assert.equal(validatePlanetary({ ...planet, oceanSalinityMgKg }), null);
}
for (const oceanSalinityMgKg of [-1, 42_001, 7_625.5, NaN]) {
  assert.ok(validatePlanetary({ ...planet, oceanSalinityMgKg }));
}
assert.equal(Math.round(surfaceGravityMilliG(planet)), 1001);
for (const surfacePressurePa of [20_000, 300_000]) {
  assert.equal(validatePlanetary({ ...planet, surfacePressurePa }), null);
}
for (const surfacePressurePa of [19_999, 300_001, 55_555.5, NaN]) {
  assert.ok(validatePlanetary({ ...planet, surfacePressurePa }));
}
assert.ok(validatePlanetary({ ...planet, meanDensityKgM3: 5000.5 }));
assert.ok(validatePlanetary({ ...planet, radiusMetres: 999_999 }));
assert.ok(validatePlanetary({ ...planet, radiusMetres: 1_000_000.5 }));
assert.ok(validatePlanetary({ ...planet, radiusMetres: 20_000_001 }));
assert.equal(surfaceGravityMilliG({ ...planet, meanDensityKgM3: 2757 }), surfaceGravityMilliG(planet) / 2);

const root = resolve(import.meta.dirname, "..");
const fixture = JSON.parse(readFileSync(resolve(root, "src/lib/project/physical-contract.fixture.json"), "utf8"));

function shape(value) {
  if (Array.isArray(value)) {
    return { kind: "array", items: value.length === 0 ? { kind: "any" } : shape(value[0]) };
  }
  if (value && typeof value === "object") {
    const fields = {};
    for (const key of Object.keys(value).sort()) fields[key] = shape(value[key]);
    return { kind: "object", fields };
  }
  if (value === null) return { kind: "null" };
  if (typeof value === "number") return { kind: "number" };
  if (typeof value === "boolean") return { kind: "boolean" };
  if (typeof value === "string") return { kind: "string" };
  throw new Error(`unsupported contract mirror value: ${typeof value}`);
}

for (const [name, expected] of Object.entries(fixture)) {
  const actual = shape(physicalContract[name]);
  assert.deepEqual(
    actual,
    expected,
    `${name} in src/lib/project/types.ts does not match the Rust JSON; regenerate the fixture only when the Rust shape is intentional`,
  );
}

console.log(`physical contract fixture matches ${Object.keys(fixture).length} Rust JSON shapes`);
