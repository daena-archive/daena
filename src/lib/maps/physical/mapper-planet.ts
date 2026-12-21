import {
  PLANETARY_LIMITS,
  earthLikePlanetary,
  insolationPpm,
  markPlanetaryCustom,
  orbitalPeriodSeconds,
  surfaceGravityMilliG,
  withOrbitalPeriodSeconds,
  type PlanetaryConfiguration,
  type PlanetaryPreset,
} from "./planetary";

export interface PlanetDraft {
  values: PlanetaryConfiguration;
  enteredYear?: number;
  invalidYear?: { days: number | null; message: string };
  replacement?: PlanetaryPreset;
}

type FieldKey = keyof typeof PLANETARY_LIMITS;
export type PlanetKey = FieldKey | "year";
type Group = keyof typeof planetGroups;

export const planetGroups = {
  day: "Day and seasons",
  star: "Star and orbit",
  size: "Size and gravity",
  air: "Atmosphere and ocean",
} as const;

function field<Key extends FieldKey>(key: Key, group: Group, label: string, unit: string, scale = 1) {
  const [low, high] = PLANETARY_LIMITS[key];
  return { key, group, label, unit, scale, min: low / scale, max: high / scale };
}

export const planetFields = [
  field("axialTiltMilliDeg", "day", "Axial tilt", "°", 1000),
  field("rotationPeriodSeconds", "day", "Hours in a day", "h", 3600),
  field("starLuminosityPpm", "star", "Star brightness", "× Sun", 1e6),
  field("starMassPpm", "star", "Star mass", "× Sun", 1e6),
  field("semiMajorAxisMilliAu", "star", "Distance", "AU", 1e6),
  field("eccentricityPpm", "star", "Eccentricity", "", 1e6),
  field("radiusMetres", "size", "Radius", "km", 1000),
  field("meanDensityKgM3", "size", "Density", "kg/m³"),
  field("retainedHeatCentiC", "air", "Retained heat", "°C", 100),
  field("bondAlbedoPpm", "air", "Reflectivity", "%", 10000),
  field("surfacePressurePa", "air", "Sea-level pressure", "Pa"),
  field("oceanSalinityMgKg", "air", "Ocean salinity", "g/kg", 1000),
];

export function changedPlanetFields(a: PlanetaryConfiguration, b: PlanetaryConfiguration) {
  return planetFields.filter(({ key }) => a[key] !== b[key]).map(({ label }) => label);
}

export function planetErrors(draft: PlanetDraft) {
  const errors: Partial<Record<PlanetKey, string>> = {};
  if (draft.invalidYear) errors.year = draft.invalidYear.message;
  for (const { key, min, max, scale, unit } of planetFields) {
    const stored = draft.values[key];
    if (!Number.isFinite(stored) || stored / scale < min || stored / scale > max) {
      errors[key] = ("Enter " + min + " to " + max + " " + unit).trim() + ".";
    } else if (!Number.isInteger(stored)) {
      errors[key] = scale === 1 ? "Enter a whole number." : "Use at most " + Math.log10(scale) + " decimal places.";
    }
  }
  return errors;
}

export function editPlanet(
  draft: PlanetDraft,
  original: PlanetaryConfiguration | undefined,
  key: PlanetKey,
  value: number | null,
): PlanetDraft {
  let invalidYear = draft.invalidYear;
  const p = draft.values;
  let patch: Partial<PlanetaryConfiguration>;
  if (key === "year") {
    // A bad pressure or tilt must not prevent fixing an independent orbit.
    const orbit = withOrbitalPeriodSeconds(
      { ...earthLikePlanetary(), starMassPpm: p.starMassPpm },
      (value ?? 0) * 86400,
    );
    if (!orbit) {
      const message = planetErrors(draft).starMassPpm
        ? "Correct the star mass first."
        : !value || value < 0
          ? "Enter a positive year in Earth days."
          : "Choose a year that puts the orbit between 0.1 and 20 AU.";
      return { values: p, invalidYear: { days: value, message } };
    }
    invalidYear = undefined;
    patch = { semiMajorAxisMilliAu: orbit.semiMajorAxisMilliAu };
  } else {
    if (key === "semiMajorAxisMilliAu" || key === "starMassPpm") invalidYear = undefined;
    const { scale } = planetFields.find((f) => f.key === key)!;
    const scaled = (value ?? NaN) * scale;
    // Keep precision errors editable. Only round floating point noise and
    // day lengths, which are stored to the nearest second.
    const nearest = Math.round(scaled);
    const round =
      Math.abs(nearest - scaled) < 1e-7 ||
      (key === "rotationPeriodSeconds" && scaled >= PLANETARY_LIMITS[key][0] && scaled <= PLANETARY_LIMITS[key][1]);
    patch = { [key]: round ? nearest : scaled };
  }
  const next = markPlanetaryCustom({ ...p, ...patch });
  const values = original && !changedPlanetFields(next, original).length ? { ...original } : next;
  const enteredYear =
    key === "year"
      ? (value ?? undefined)
      : key === "semiMajorAxisMilliAu" || key === "starMassPpm"
        ? undefined
        : draft.enteredYear;
  return { values, invalidYear, enteredYear };
}

export function planetReadouts(draft: PlanetDraft) {
  const p = draft.values;
  const defaults = earthLikePlanetary();
  const seconds = draft.invalidYear
    ? null
    : orbitalPeriodSeconds({
        ...defaults,
        starMassPpm: p.starMassPpm,
        semiMajorAxisMilliAu: p.semiMajorAxisMilliAu,
      });
  const gravity = surfaceGravityMilliG({
    ...defaults,
    radiusMetres: p.radiusMetres,
    meanDensityKgM3: p.meanDensityKgM3,
  });
  const light = insolationPpm({
    ...defaults,
    starLuminosityPpm: p.starLuminosityPpm,
    semiMajorAxisMilliAu: p.semiMajorAxisMilliAu,
  });
  const year = seconds == null ? null : seconds / 86400;
  const local = seconds == null || planetErrors(draft).rotationPeriodSeconds ? null : seconds / p.rotationPeriodSeconds;
  return {
    year,
    local,
    gravity: gravity == null ? "—" : compact(gravity / 1000) + " g",
    sunlight: light == null ? "—" : compact(light / 1e6) + "×",
    summaries: {
      day: p.axialTiltMilliDeg / 1000 + "° tilt · " + compact(p.rotationPeriodSeconds / 3600) + " h day",
      star: p.starLuminosityPpm / 1e6 + "× Sun · " + p.semiMajorAxisMilliAu / 1e6 + " AU",
      size: p.radiusMetres / 1000 + " km · " + p.meanDensityKgM3 + " kg/m³",
      air: p.surfacePressurePa / 1000 + " kPa · " + p.oceanSalinityMgKg / 1000 + " g/kg salt",
    },
  };
}

export function compact(value: number) {
  return Number(value.toPrecision(4)).toString();
}
