import { localizeUi } from "../../i18n/ui.ts";
import mapperLimits from "./mapper-planet-limits.json" with { type: "json" };
export type PlanetaryPreset = "earth-like" | "low-tilt" | "high-tilt" | "slow-rotating" | "close-orbit" | "custom";

export interface PlanetaryConfiguration {
  version: 1;
  preset: PlanetaryPreset;
  starLuminosityPpm: number;
  starMassPpm: number;
  semiMajorAxisMilliAu: number;
  eccentricityPpm: number;
  axialTiltMilliDeg: number;
  rotationPeriodSeconds: number;
  retainedHeatCentiC: number;
  bondAlbedoPpm: number;
  meanDensityKgM3: number;
  surfacePressurePa: number;
  oceanSalinityMgKg: number;
  radiusMetres: number;
}

const GRAVITATIONAL_CONSTANT = 6.6743e-11;
// Match the Julian year used by worldgen's season and water budgets.
const JULIAN_YEAR_SECONDS = 31_557_600;
const EARTH_GRAVITY_MS2 = 9.80665;
export const EARTH_RADIUS_METRES = 6_371_000;

// New worlds must satisfy both the stored planetary configuration and
// worldgen::PlanetSettings. The two ranges are not identical.
// Retained heat includes the 14 °C reference above worldgen’s offset.
export const PLANETARY_LIMITS = mapperLimits satisfies Record<
  Exclude<keyof PlanetaryConfiguration, "version" | "preset">,
  number[]
>;

export function earthLikePlanetary(): PlanetaryConfiguration {
  return {
    version: 1,
    preset: "earth-like",
    starLuminosityPpm: 1_000_000,
    starMassPpm: 1_000_000,
    semiMajorAxisMilliAu: 1_000_000,
    eccentricityPpm: 16_710,
    axialTiltMilliDeg: 23_440,
    rotationPeriodSeconds: 86_400,
    retainedHeatCentiC: 1_400,
    bondAlbedoPpm: 306_000,
    meanDensityKgM3: 5_514,
    surfacePressurePa: 101_325,
    oceanSalinityMgKg: 35_000,
    radiusMetres: EARTH_RADIUS_METRES,
  };
}

export function planetaryFromPreset(preset: PlanetaryPreset): PlanetaryConfiguration {
  const configuration = earthLikePlanetary();
  configuration.preset = preset;
  if (preset === "low-tilt") configuration.axialTiltMilliDeg = 5_000;
  if (preset === "high-tilt") configuration.axialTiltMilliDeg = 40_000;
  if (preset === "slow-rotating") configuration.rotationPeriodSeconds = 259_200;
  if (preset === "close-orbit") configuration.semiMajorAxisMilliAu = 700_000;
  return configuration;
}

export function markPlanetaryCustom(configuration: PlanetaryConfiguration): PlanetaryConfiguration {
  return { ...configuration, preset: "custom" };
}

export function validatePlanetary(configuration: PlanetaryConfiguration): string | null {
  if (configuration.version !== 1) return localizeUi("Unsupported planetary configuration version.");
  for (const key of Object.keys(PLANETARY_LIMITS) as (keyof typeof PLANETARY_LIMITS)[]) {
    const [min, max] = PLANETARY_LIMITS[key];
    const value = configuration[key];
    if (!Number.isFinite(value) || value < min || value > max) {
      return localizeUi("Planetary configuration is outside the supported range.");
    }
    if (!Number.isInteger(value)) return "Planetary settings must be whole numbers in their stored units.";
  }
  return null;
}

function finiteOrNull(value: number): number | null {
  return Number.isFinite(value) ? value : null;
}

export function orbitalPeriodSeconds(configuration: PlanetaryConfiguration): number | null {
  if (validatePlanetary(configuration)) return null;
  const mass = configuration.starMassPpm / 1_000_000;
  const au = configuration.semiMajorAxisMilliAu / 1_000_000;
  return finiteOrNull((JULIAN_YEAR_SECONDS * au ** 1.5) / Math.sqrt(mass));
}

export function insolationPpm(configuration: PlanetaryConfiguration): number | null {
  if (validatePlanetary(configuration)) return null;
  const au = configuration.semiMajorAxisMilliAu / 1_000_000;
  return finiteOrNull(configuration.starLuminosityPpm / (au * au));
}

export function surfaceGravityMilliG(configuration: PlanetaryConfiguration): number | null {
  if (validatePlanetary(configuration)) return null;
  const gravity =
    (((4 / 3) * Math.PI * GRAVITATIONAL_CONSTANT * configuration.meanDensityKgM3 * configuration.radiusMetres) /
      EARTH_GRAVITY_MS2) *
    1_000;
  return finiteOrNull(gravity);
}

export function withOrbitalPeriodSeconds(
  configuration: PlanetaryConfiguration,
  seconds: number,
): PlanetaryConfiguration | null {
  if (!Number.isFinite(seconds) || seconds <= 0) return null;
  const mass = configuration.starMassPpm / 1_000_000;
  const semiMajorAxisMilliAu = Math.round(Math.cbrt((seconds / JULIAN_YEAR_SECONDS) ** 2 * mass) * 1_000_000);
  const next = markPlanetaryCustom({ ...configuration, semiMajorAxisMilliAu });
  return validatePlanetary(next) ? null : next;
}
