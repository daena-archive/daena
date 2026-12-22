import type { FeatureLike } from "ol/Feature.js";
import Fill from "ol/style/Fill.js";
import Stroke from "ol/style/Stroke.js";
import Style from "ol/style/Style.js";
import Text from "ol/style/Text.js";

export const TERRAIN_IMAGERY_STYLE_ID = "daena-atlas-imagery";
export const TERRAIN_RELIEF_STYLE_ID = "daena-atlas-relief";

export const TERRAIN_VECTOR_LAYERS = [
  "rivers",
  "streams",
  "coastline",
  "lakes",
  "contours",
  "ice-edge",
  "wind",
  "ocean-currents",
] as const;
export type TerrainVectorLayerId = (typeof TERRAIN_VECTOR_LAYERS)[number];

// The engine samples 30° solar-longitude sectors. Month 1 centres
// on the northern spring equinox, independently of the authored calendar.
export const ORBITAL_MONTHS = Array.from({ length: 12 }, (_, index) => {
  const event = ["N spring equinox", "N summer solstice", "N autumn equinox", "N winter solstice"][index / 3];
  return `${index + 1} · ${index * 30}°${event ? " · " + event : ""}`;
});

/** Highest Strahler order the engine produces on Earthlike worlds. */
const MAX_RIVER_ORDER = 5;

/** Order 1 is 0.5 px. Order 5 is 1.2 px. Width grows 6% per zoom above 8. */
export function streamWidthPx(order: number, zoom: number): number {
  const t = Math.min(1, Math.max(0, (order - 1) / (MAX_RIVER_ORDER - 1)));
  const base = 0.5 + t * 0.7;
  const clamped = Math.min(12, Math.max(8, zoom));
  return base * (1 + 0.06 * (clamped - 8));
}

/** A minimum symbol for unresolved rivers. At close zoom a pixel-wide channel uses its actual size. */
export function riverWidthPx(order: number, zoom: number): number {
  const t = Math.min(1, Math.max(0, (order - 1) / (MAX_RIVER_ORDER - 1)));
  const u = Math.min(1, Math.max(0, (zoom - 5) / 4));
  const detail = Math.min(1, Math.max(0, (zoom - 9) / 2));
  return (0.35 + t * (0.65 + u)) * (1 - detail) + 0.85 * detail;
}

const coastStroke = new Stroke({ color: "#1c242a", width: 1 });
const lakeStroke = new Stroke({ color: "#3a6f96", width: 1 });
const contourStroke = new Stroke({ color: "rgba(110, 80, 50, 0.55)", width: 0.7 });
const indexStroke = new Stroke({ color: "rgba(110, 80, 50, 0.55)", width: 1.25 });

// Width includes the direction taper from the shared Studio/print tracer.
// Cache only the finite set of widths, independent of tile and season.
export function flowVectorStyle(color: string): (feature: FeatureLike) => Style {
  const styles = Array.from(
    { length: 49 },
    (_, i) => new Style({ stroke: new Stroke({ color, width: i / 10, lineCap: "round", lineJoin: "round" }) }),
  );
  return (feature) => styles[Number(feature.get("width_tenths"))] ?? styles[16];
}

export function coastVectorStyle(): Style {
  return new Style({ stroke: coastStroke });
}

export function lakeVectorStyle(): Style {
  return new Style({ stroke: lakeStroke });
}

export function contourVectorStyle(
  zoomFor: (resolution: number) => number,
): (feature: FeatureLike, resolution: number) => Style {
  return (feature, resolution) => {
    const index = feature.get("index") === true;
    const zoom = zoomFor(resolution);
    const elevation = feature.get("elevation_m");
    const label = index && zoom >= 9 && elevation != null ? String(elevation) : "";
    return new Style({
      stroke: index ? indexStroke : contourStroke,
      text: label
        ? new Text({
            text: label,
            placement: "line",
            repeat: 420,
            font: "600 11px system-ui",
            fill: new Fill({ color: "rgba(90, 64, 36, 0.9)" }),
            stroke: new Stroke({ color: "rgba(255, 250, 240, 0.8)", width: 2 }),
          })
        : undefined,
    });
  };
}

export function streamVectorStyle(
  relief: boolean,
  zoomFor: (resolution: number) => number,
): (feature: FeatureLike, resolution: number) => Style {
  const rgb = relief ? "59, 110, 165" : "46, 88, 104";
  return (feature, resolution) => {
    const raw = feature.get("order");
    const order = typeof raw === "number" ? raw : Number(raw);
    const zoom = zoomFor(resolution);
    return new Style({
      stroke: new Stroke({
        color: feature.get("source") === "glacier-melt" ? "rgba(72, 190, 207, 0.7)" : `rgba(${rgb}, 0.7)`,
        width: streamWidthPx(Number.isFinite(order) ? order : 1, zoom),
      }),
    });
  };
}

export function riverVectorStyle(
  relief: boolean,
  zoomFor: (resolution: number) => number,
  labelFor: (id: string) => string,
): (feature: FeatureLike, resolution: number) => Style | Style[] {
  return (feature, resolution) => {
    const raw = feature.get("strahler_order");
    const order = typeof raw === "number" ? raw : Number(raw);
    const zoom = zoomFor(resolution);
    const id = String(feature.get("id") ?? "");
    const label = zoom >= 7 ? labelFor(id) : "";
    const zoomWidth = riverWidthPx(Number.isFinite(order) ? order : 1, zoom);
    // Projected once per whole reach on the server, including latitude and planet radius.
    const projected = Number(feature.get("projected_width_m"));
    const channel = resolution > 0 && Number.isFinite(projected) ? projected / resolution : 0;
    const width = Math.max(zoomWidth, channel);
    const metres = Number(feature.get("mean_depth_m")) || 0;
    const depth = metres / (metres + 3);
    const source = feature.get("source");
    const color =
      source === "lake-outlet"
        ? "#1a849c"
        : source === "glacier-melt"
          ? "#48becf"
          : relief
            ? "#3b6ea5"
            : channel < 1
              ? "#2e5868"
              : [Math.round(60 - 34 * depth), Math.round(120 - 54 * depth), Math.round(138 - 51 * depth), 1];
    // Shoreline contacts keep the channel open as the shallow banks disappear.
    const bank = Number(feature.get("bank_fraction") ?? 1);
    const margin = Math.min(1, Math.max(0, width - 3)) * Math.min(3, Math.max(0.75, width * 0.12)) * bank;
    const main = new Style({
      zIndex: width > 3 ? 1 : 0,
      stroke: new Stroke({ color, width: width - 2 * margin, lineCap: "round", lineJoin: "round" }),
      text: label
        ? new Text({
            text: label,
            placement: "line",
            repeat: 520,
            font: "600 12px system-ui",
            fill: new Fill({ color: "#edf2ec" }),
            stroke: new Stroke({ color: "#1b2822", width: 3 }),
          })
        : undefined,
    });
    if (!margin) return main;
    return [
      new Style({
        zIndex: 0,
        stroke: new Stroke({ color: relief ? "#719bc4" : "#518790", width, lineCap: "round", lineJoin: "round" }),
      }),
      main,
    ];
  };
}
