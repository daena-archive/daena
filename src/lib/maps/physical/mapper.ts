import type { PhysicalGenerationInput } from "$lib/project/types";
import type { PlanetaryConfiguration } from "./planetary";
import { changedPlanetFields } from "./mapper-planet";

export type WorldInput = PhysicalGenerationInput & {
  settings: { planetary: PlanetaryConfiguration };
};

export interface WorldPreview {
  input: WorldInput;
  jobId: string;
  identity: string;
  expiresAt: number;
  actualLandFractionPpm: number | null;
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
  if (preset === "earthlike") return planetLabels["earth-like"];
  return preset.replaceAll("-", " ").replace(/^./, (first) => first.toUpperCase());
}

export const planetLabels = {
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
        ? "Custom · " + settings.targetLandFractionPpm / 10000 + "% land target"
        : presetLabel(settings.preset),
    Seed: seed,
    Detail: settings.resolution === 512 ? "Standard · 512" : "Detailed · 1024",
    Planet: planetLabels[p.preset],
    "Tilt / day": p.axialTiltMilliDeg / 1000 + "° · " + p.rotationPeriodSeconds / 3600 + " h",
    "Radius / density": p.radiusMetres / 1000 + " km · " + p.meanDensityKgM3 + " kg/m³",
    Pressure: p.surfacePressurePa + " Pa",
    Salinity: p.oceanSalinityMgKg / 1000 + " g/kg",
    "Heat / reflectivity": p.retainedHeatCentiC / 100 + " °C · " + p.bondAlbedoPpm / 10000 + "%",
    "Distance / eccentricity": p.semiMajorAxisMilliAu / 1000000 + " AU · " + p.eccentricityPpm / 1000000,
    "Star mass / light": p.starMassPpm / 1000000 + " / " + p.starLuminosityPpm / 1000000 + " × Sun",
  };
}
