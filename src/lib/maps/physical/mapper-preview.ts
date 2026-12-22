import type { PhysicalClimateProducts, PhysicalHydrologyProducts, PhysicalHazardProducts } from "$lib/project/client";
import { physicalViewIndex } from "../native-vector/coordinates";
import { seaIce, surfaceWater, type ClimateOverlayMode, type PhysicalRasterPaintOptions } from "./raster";

export const views = {
  terrain: "Terrain",
  temperature: "Temperature",
  precipitation: "Rainfall",
  biome: "Biomes",
  freeze: "Freeze",
  wind: "Wind",
  aridity: "Aridity",
  storm: "Storm genesis",
  "storm-track": "Storm tracks",
};
export const seasons = { annual: "Annual", summer: "Northern summer", winter: "Northern winter" };
export const overlays = {
  iceVisible: "Ice cover",
  lakesVisible: "Inland water",
  windsVisible: "Annual wind streamlines",
  earthquakeHazardVisible: "Earthquake hazard",
  volcanicHazardVisible: "Volcanic hazard",
  volcanicSourcesVisible: "Volcanoes",
};
export type Display = { view: keyof typeof views; season: keyof typeof seasons } & Record<
  keyof typeof overlays,
  boolean
>;
export const initialDisplay: Display = {
  view: "terrain",
  season: "annual",
  iceVisible: true,
  lakesVisible: true,
  windsVisible: false,
  earthquakeHazardVisible: false,
  volcanicHazardVisible: false,
  volcanicSourcesVisible: false,
};
const seasonal: Partial<Record<Display["view"], Record<Display["season"], ClimateOverlayMode>>> = {
  temperature: { annual: "annual", summer: "nh-summer", winter: "nh-winter" },
  precipitation: { annual: "precipitation", summer: "precipitation-nh-summer", winter: "precipitation-nh-winter" },
  wind: { annual: "wind", summer: "wind-nh-summer", winter: "wind-nh-winter" },
};
export function hasSeasons(view: Display["view"]) {
  return !!seasonal[view];
}
export type Products = {
  climate: PhysicalClimateProducts;
  hydrology: PhysicalHydrologyProducts;
  hazards: PhysicalHazardProducts;
  water: ReturnType<typeof surfaceWater>;
};

export function paintOptions({ climate, hazards, water }: Products, display: Display): PhysicalRasterPaintOptions {
  const { view, season, ...flags } = display;
  return {
    ...flags,
    water,
    iceVisible: view === "terrain" && flags.iceVisible,
    climateOverlay: seasonal[view]?.[season] ?? (view === "terrain" || view === "temperature" ? "off" : view),
    climateAnnualCentiC: climate.temperatureCentiC,
    climateNhSummerCentiC: climate.temperatureNhSummerCentiC,
    climateNhWinterCentiC: climate.temperatureNhWinterCentiC,
    climateWindEastMilli: climate.windEastMilli,
    climateWindNorthMilli: climate.windNorthMilli,
    climateWindEastNhSummerMilli: climate.windEastNhSummerMilli,
    climateWindNorthNhSummerMilli: climate.windNorthNhSummerMilli,
    climateWindEastNhWinterMilli: climate.windEastNhWinterMilli,
    climateWindNorthNhWinterMilli: climate.windNorthNhWinterMilli,
    climatePrecipitationMm: climate.precipitationMmPerYear,
    climatePrecipitationNhSummerMm: climate.precipitationNhSummerMm,
    climatePrecipitationNhWinterMm: climate.precipitationNhWinterMm,
    climateAridityPpm: climate.aridityPpm,
    climateBiomeClass: climate.biomeClass,
    climateBiomeFill: climateBiomeFills(climate),
    climateStormSuitabilityPpm: climate.stormSuitabilityPpm,
    climateStormTrackPpm: climate.stormTrackPpm,
    earthquakeHazardPpm: hazards.earthquakeHazardPpm,
    volcanicHazardPpm: hazards.volcanicHazardPpm,
    volcanicSources: hazards.volcanicSources,
  };
}

function biomeFill(entry: { fill: string }): [number, number, number] {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(entry.fill);
  if (!match) return [120, 120, 124];
  return [parseInt(match[1], 16), parseInt(match[2], 16), parseInt(match[3], 16)];
}

function climateBiomeFills(climate: PhysicalClimateProducts) {
  const fills: [number, number, number][] = [];
  for (const entry of climate.biomeLegend ?? []) {
    fills[entry.id] = biomeFill(entry);
  }
  return fills;
}

export type Location = [number, number];
const percent = (ppm: number) => (ppm / 10_000).toLocaleString("en-US", { maximumFractionDigits: 2 }) + "%";
const degrees = (value: number) => (value / 100).toFixed(1) + " °C";
function wind(east: number, north: number) {
  const speed = Math.hypot(east, north);
  if (speed < 50) return "below 0.05 m/s";
  const bearing = Math.round((Math.atan2(east, north) * 180) / Math.PI + 360) % 360;
  return (speed / 1000).toFixed(1) + " m/s toward " + bearing + "°";
}

export function inspectLocation(
  point: Location,
  { hydrology: h, water, climate: c, hazards }: Products,
  display: Display,
) {
  const i = physicalViewIndex(point[0], point[1], h.width, h.height);
  const height = Math.round((h.waterLevelMm[i] - h.seaLevelMm) / 1000);
  const elevation = Math.abs(height) + " m " + (height < 0 ? "below" : "above") + " sea level";
  const terrain = water.ocean[i]
    ? "Ocean · " + Math.round(h.bathymetryMm[i] / 1000) + " m deep"
    : (water.inland[i] ? "Inland water" : "Land") + " · " + elevation;
  const coordinates =
    Math.abs(point[1]).toFixed(3) +
    "°" +
    (point[1] < 0 ? "S" : "N") +
    " " +
    Math.abs(point[0]).toFixed(3) +
    "°" +
    (point[0] < 0 ? "W" : "E");
  const season = hasSeasons(display.view) ? display.season : "annual";
  const summer = c.temperatureNhSummerCentiC[i],
    winter = c.temperatureNhWinterCentiC[i];
  const seasonal = {
    annual: [c.temperatureCentiC[i], c.precipitationMmPerYear[i], c.windEastMilli[i], c.windNorthMilli[i]],
    summer: [summer, c.precipitationNhSummerMm[i], c.windEastNhSummerMilli[i], c.windNorthNhSummerMilli[i]],
    winter: [winter, c.precipitationNhWinterMm[i], c.windEastNhWinterMilli[i], c.windNorthNhWinterMilli[i]],
  };
  const [temperature, rain, east, north] = seasonal[season];
  const biome = c.biomeClass[i];
  const biomeName = c.biomeLegend.find((entry) => entry.id === biome)?.name || "Unclassified";
  const ice = seaIce(biome) ? " · " + biomeName : h.iceCells[i] ? " · Ice cover" : "";
  const readings: Record<Display["view"], string> = {
    terrain: terrain + ice,
    temperature: seasons[season] + " temperature " + degrees(temperature),
    precipitation:
      seasons[season] + " rainfall " + rain.toLocaleString("en-US") + (season === "annual" ? " mm/yr" : " mm"),
    biome: "Biome · " + biomeName,
    wind: seasons[season] + " wind " + wind(east, north),
    freeze: "Northern summer " + degrees(summer) + " · Northern winter " + degrees(winter),
    aridity: water.ocean[i] ? "Ocean · Land aridity does not apply" : "Aridity " + percent(c.aridityPpm[i]),
    storm: "Storm genesis · " + percent(c.stormSuitabilityPpm[i]) + " of peak",
    "storm-track": "Storm track · " + percent(c.stormTrackPpm[i]) + " of peak",
  };
  const details = Object.entries(readings)
    .filter(([key]) => key !== display.view && !(key === "aridity" && water.ocean[i]))
    .map(([, value]) => value);
  if (display.windsVisible && display.view !== "wind" && season !== "annual") {
    details.push("Annual wind streamlines · " + wind(c.windEastMilli[i], c.windNorthMilli[i]));
  }
  details.push(
    "Storm intensity " + percent(c.stormIntensityPpm[i]),
    "Earthquake hazard " + percent(hazards.earthquakeHazardPpm[i]),
    "Volcanic hazard " + percent(hazards.volcanicHazardPpm[i]),
  );
  return { coordinates, headline: readings[display.view], details };
}

export const scales: Partial<Record<Display["view"], [string, string, string]>> = {
  terrain: ["#5c8440, #b08c4e, #84603a, #e8e4e0", "Sea level", "4,000+ m"],
  temperature: ["#2850b4, #dcdca0, #c44030", "−35 °C or colder", "40 °C or hotter"],
  precipitation: ["#c4a870, #2060b0", "0 mm", "1,400+ mm"],
  aridity: ["#60945c, #d2a460", "0% humid", "100% dry"],
  storm: ["#304870, #d46040", "0%", "100%"],
  "storm-track": ["#304870, #d46040", "0%", "100%"],
};
