import type { PhysicalGenerationInput } from "$lib/project/types";
import type { PlanetaryConfiguration } from "./planetary";

export type WorldInput = PhysicalGenerationInput & {
  settings: { planetary: PlanetaryConfiguration };
};

export interface WorldPreview {
  input: WorldInput;
  jobId: string;
  identity: string;
  expiresAt: number;
}

const planetFields = {
  axialTiltMilliDeg: "Tilt",
  rotationPeriodSeconds: "Day length",
  starLuminosityPpm: "Star brightness",
  starMassPpm: "Star mass",
  semiMajorAxisMilliAu: "Orbit distance",
  eccentricityPpm: "Orbit stretch",
  retainedHeatCentiC: "Retained heat",
  bondAlbedoPpm: "Reflectivity",
  radiusMetres: "Planet size",
  meanDensityKgM3: "Density",
  surfacePressurePa: "Pressure",
  oceanSalinityMgKg: "Salinity",
} satisfies Record<Exclude<keyof PlanetaryConfiguration, "version" | "preset">, string>;

export function changedPlanetFields(a: PlanetaryConfiguration, b: PlanetaryConfiguration) {
  return (Object.keys(planetFields) as (keyof typeof planetFields)[])
    .filter((key) => a[key] !== b[key])
    .map((key) => planetFields[key]);
}

export function changedSettings(before: WorldInput, after: WorldInput) {
  const changes: string[] = [];
  if (before.seed !== after.seed) changes.push("Seed");
  const a = before.settings,
    b = after.settings;
  if (a.preset !== b.preset) changes.push("World preset");
  if (a.resolution !== b.resolution) changes.push("Resolution");
  if (a.targetLandFractionPpm !== b.targetLandFractionPpm) changes.push("Land fraction");
  const planet = changedPlanetFields(a.planetary, b.planetary);
  if (!planet.length && a.planetary.preset !== b.planetary.preset) changes.push("Planet preset");
  return [...changes, ...planet];
}

export function presetLabel(preset: string) {
  return preset.replaceAll("-", " ").replace(/^./, (first) => first.toUpperCase());
}

const planetLabels = {
  "earth-like": "Earth-like",
  "low-tilt": "Mild seasons",
  "high-tilt": "Strong seasons",
  "slow-rotating": "Long days",
  "close-orbit": "Close orbit",
  custom: "Custom",
};

export function reviewDetails({ seed, settings }: WorldInput) {
  const p = settings.planetary;
  return {
    World:
      settings.preset === "custom"
        ? "Custom · " + settings.targetLandFractionPpm / 10000 + "% land"
        : presetLabel(settings.preset),
    Seed: seed,
    Detail: settings.resolution === 512 ? "Standard · 512" : "Detailed · 1024",
    Planet: planetLabels[p.preset],
    "Tilt / day": p.axialTiltMilliDeg / 1000 + "° · " + p.rotationPeriodSeconds / 3600 + " h",
    "Radius / density": p.radiusMetres / 1000 + " km · " + p.meanDensityKgM3 + " kg/m³",
    Pressure: p.surfacePressurePa + " Pa",
    Salinity: p.oceanSalinityMgKg / 1000 + " g/kg",
    "Heat / reflectivity": p.retainedHeatCentiC / 100 + " °C · " + p.bondAlbedoPpm / 1000000,
    "Distance / stretch": p.semiMajorAxisMilliAu / 1000000 + " AU · " + p.eccentricityPpm / 1000000,
    "Star mass / light": p.starMassPpm / 1000000 + " / " + p.starLuminosityPpm / 1000000 + " × Sun",
  };
}
