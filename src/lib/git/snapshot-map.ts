import { localizeUi } from "$lib/i18n/ui";
import {
  IMAGE_MAX_RASTER_LAYERS,
  MAP_ENTITY_TYPE,
  PHYSICAL_PROVIDER,
  VECTOR_MAX_FEATURES,
  VECTOR_MAX_LAYERS,
} from "../../../packages/plugin-sdk/src/maps";
import type { GitSnapshot } from "$lib/project/client";
import LineString from "ol/geom/LineString.js";
import Polygon from "ol/geom/Polygon.js";
import {
  backgroundsFromDescriptor,
  isOpenLayersDescriptor,
  parseCoordinateSpace,
  PHYSICAL_COORDINATE_SPACE,
} from "$lib/maps/editor/coordinate-space";
import type { Frame, Layout } from "$lib/maps/canvas/model";
import {
  dropRetiredPhysicalLayers,
  isReservedPhysicalLayerId,
  parseVectorCollection,
  parseVectorLayers,
} from "$lib/maps/native-vector/source";
import { BASE_LAYER_ID, DEFAULT_VECTOR_LAYER_STYLE, type VectorFeature } from "$lib/maps/native-vector/types";

export type ReadMapAsset = (mapId: string, assetId: string, signal: AbortSignal) => Promise<string>;

export function snapshotFrames(value: unknown, entries: GitSnapshot["snapshot"]["entities"]) {
  const layout = value as Layout | null;
  if (layout?.schemaVersion !== 1 || !Array.isArray(layout.frames) || layout.frames.length > 100) return null;
  const valid = (f: Frame) =>
    f &&
    typeof f.mapId === "string" &&
    [f.x, f.y].every((n) => Number.isInteger(n) && Math.abs(n) <= 10_000_000) &&
    [f.width, f.height].every((n) => Number.isInteger(n) && n >= 120 && n <= 8192);
  if (!layout.frames.every(valid) || new Set(layout.frames.map((f) => f.mapId)).size !== layout.frames.length)
    return null;
  const names = new Map(entries.filter((e) => e.entity_type === MAP_ENTITY_TYPE).map((e) => [e.id, e.name]));
  return layout.frames.map((frame) => ({ ...frame, name: names.get(frame.mapId) }));
}

// Only the host may supply images. Saved style strings must never become
// paint servers or external references inside the SVG.
export function paint(value: string, fallback: string) {
  return /^#[0-9a-f]{6}$/i.test(value) ? value : fallback;
}

// Unit-radius equivalents of the built-in map markers.
function marker(icon: string | null | undefined) {
  switch (icon) {
    case "square":
      return "M-.707,-.707H.707V.707H-.707Z";
    case "diamond":
      return "M0,-1L1,0L0,1L-1,0Z";
    case "triangle":
      return "M0,-1L.866,.5L-.866,.5Z";
    case "star":
      return "M0,-1L.267,-.368L.951,-.309L.432,.14L.588,.809L0,.455L-.588,.809L-.432,.14L-.951,-.309L-.267,-.368Z";
  }
}

export async function loadSnapshotMap(
  result: GitSnapshot,
  id: string,
  read: ReadMapAsset,
  signal: AbortSignal,
  compact: boolean,
) {
  const fields = result.snapshot.fields.filter((f) => f.entity_id === id && f.namespace === "maps");
  const field = (key: string) => fields.find((f) => f.key === key)?.value;
  const map = field("map") as
    | { schemaVersion?: number; provider?: { id?: string }; sourceAssetId?: string; authoredSourceAssetId?: string }
    | undefined;
  if (map?.schemaVersion !== 1) return null;
  const physical = map.provider?.id === PHYSICAL_PROVIDER;
  const space = physical
    ? PHYSICAL_COORDINATE_SPACE
    : isOpenLayersDescriptor(map) && parseCoordinateSpace(map.coordinateSpace);
  if (!space || !map.sourceAssetId) return null;
  const [left, bottom, right, top] = space.extent;
  const width = 1000;
  const height = (width * (top - bottom)) / (right - left);
  if (!(height > 0 && Number.isFinite(height))) return null;
  const files = new Map(
    result.snapshot.assets.filter((f) => f.entity_id === id && f.namespace === "maps").map((f) => [f.id, f]),
  );
  const warnings = new Set<string>();
  async function asset(key: string, image: boolean) {
    signal.throwIfAborted();
    const file = files.get(key);
    if (!file) return;
    const included = image ? result.images[file.path] : result.maps[key];
    try {
      const data = included ?? (await read(id, key, signal));
      if (!image || /^data:image\/(png|jpeg|webp|svg\+xml);base64,/.test(data)) return data;
    } catch {
      signal.throwIfAborted();
    }
  }
  const sourceId = physical ? map.authoredSourceAssetId : map.sourceAssetId;
  const source = sourceId && (await asset(sourceId, false));
  let features: VectorFeature[] = [];
  try {
    if (source) features = parseVectorCollection(new TextEncoder().encode(source)).features;
    else warnings.add("Saved drawings are unavailable.");
  } catch {
    warnings.add("The saved drawings could not be read.");
  }
  const parsed = parseVectorLayers(field("layers"));
  const definitions = physical ? dropRetiredPhysicalLayers(parsed) : parsed;
  if (features.length > VECTOR_MAX_FEATURES || definitions.length > VECTOR_MAX_LAYERS + IMAGE_MAX_RASTER_LAYERS)
    return null;
  const limited = compact && features.length > 500;
  const groups = new Map<string, VectorFeature[]>();
  for (const f of limited ? features.slice(0, 500) : features) {
    const key = f.properties.daena.layerId;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(f);
  }
  if (groups.has(BASE_LAYER_ID) && !definitions.some((l) => l.id === BASE_LAYER_ID)) {
    definitions.push({
      id: BASE_LAYER_ID,
      kind: "vector",
      name: localizeUi("Base geography"),
      order: -1,
      defaultVisible: true,
      locked: true,
      opacity: 1,
      blendMode: "normal",
      selector: {},
      style: DEFAULT_VECTOR_LAYER_STYLE,
    });
  }

  // Use unclamped coordinates so the viewBox clips out-of-bounds shapes
  // and calibrated backgrounds instead of stretching them to the edges.
  const position = ([x, y]: readonly number[]) => [
    ((x - left) * width) / (right - left),
    ((space.kind === "image" ? y - bottom : top - y) * height) / (top - bottom),
  ];
  function labelPosition({ geometry }: VectorFeature) {
    switch (geometry.type) {
      case "Point":
        return position(geometry.coordinates);
      case "MultiPoint":
        return position(geometry.coordinates[0]);
      case "LineString":
      case "MultiLineString":
        return position(
          new LineString(
            geometry.type === "LineString" ? geometry.coordinates : geometry.coordinates[0],
          ).getCoordinateAt(0.5),
        );
      case "Polygon":
      case "MultiPolygon":
        return position(
          new Polygon(geometry.type === "Polygon" ? geometry.coordinates : geometry.coordinates[0])
            .getInteriorPoint()
            .getCoordinates(),
        );
    }
  }
  function shape(feature: VectorFeature) {
    const geometry = feature.geometry;
    const stroke = (line: number[][]) => "M" + line.map(position).join("L");
    const polygon = (rings: number[][][]) => rings.map((line) => stroke(line) + "Z").join("");
    switch (geometry.type) {
      case "Point":
        return { points: [position(geometry.coordinates)] };
      case "MultiPoint":
        return { points: geometry.coordinates.map(position) };
      case "LineString":
        return { path: stroke(geometry.coordinates), filled: false };
      case "MultiLineString":
        return { path: geometry.coordinates.map(stroke).join(""), filled: false };
      case "Polygon":
        return { path: polygon(geometry.coordinates), filled: true };
      case "MultiPolygon":
        return { path: geometry.coordinates.map(polygon).join(""), filled: true };
    }
  }
  const backgrounds = [];
  if (physical) {
    const url = await asset(map.sourceAssetId, true);
    if (url) backgrounds.push({ url, x: 0, y: 0, width, height, opacity: 1 });
    else warnings.add("Terrain is unavailable for this version of the world.");
  }
  for (const bg of backgroundsFromDescriptor(map).sort((a, b) => a.order - b.order)) {
    if (!bg.visible) continue;
    const url = await asset(bg.assetId, true);
    if (!url) {
      warnings.add("A saved background is unavailable.");
      continue;
    }
    const [x1, y1] = position(bg.extent);
    const [x2, y2] = position(bg.extent.slice(2));
    backgrounds.push({
      url,
      x: Math.min(x1, x2),
      y: Math.min(y1, y2),
      width: Math.abs(x2 - x1),
      height: Math.abs(y2 - y1),
      opacity: bg.opacity,
    });
  }
  const layers = [];
  for (const layer of definitions.sort((a, b) => a.order - b.order)) {
    if (physical && isReservedPhysicalLayerId(layer.id) && !groups.has(layer.id)) continue;
    const image = layer.kind === "raster" ? await asset(layer.rasterAssetId, true) : undefined;
    if (layer.kind === "raster" && !image) warnings.add("A saved raster layer is unavailable.");
    const shapes = (groups.get(layer.id) ?? []).map((f) => {
      const props = f.properties.daena;
      const style = { ...DEFAULT_VECTOR_LAYER_STYLE, ...layer.style, ...props.style };
      const label = props.label ?? style.label;
      const text = label?.source === "explicit" ? label.text : props.name;
      return {
        ...shape(f),
        marker: marker(style.icon),
        style,
        name: props.name,
        label,
        text,
        anchor: !compact && label && text ? labelPosition(f) : null,
      };
    });
    groups.delete(layer.id);
    layers.push({ ...layer, image, shapes });
  }
  if (groups.size) warnings.add("Some drawings have no matching layer.");
  return { width, height, physical, backgrounds, layers, warnings: [...warnings], limited };
}
