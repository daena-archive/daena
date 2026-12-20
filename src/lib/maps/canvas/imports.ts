import type { MapBackgroundRef, MapCoordinateSpace } from "../../../../packages/plugin-sdk/src/maps";
import { IMAGE_MAX_RASTER_LAYERS, VECTOR_MAX_LAYERS } from "../../../../packages/plugin-sdk/src/maps";
import { project } from "$lib/project/client";
import {
  addBackgroundCommand,
  copyFeaturesForPaste,
  replaceBackgroundCommand,
  encodeLayersField,
  extentOfGeometry,
  newVectorLayer,
  nextBackgroundOrder,
  nextLayerOrder,
  type MapCommand,
  type MapDocument,
} from "../editor";
import {
  backgroundsFromDescriptor,
  coordinateSpaceFromDescriptor,
  DEFAULT_WORLD_SPACE,
  mapPositions,
  type Extent4,
} from "../editor/coordinate-space";
import type { VectorFeature, VectorLayerDefinition } from "../native-vector/types";
import { blankMap, dimension } from "./model";

export type CanvasImage = { id: string; mimeType: string; data: string };
export type BackgroundPlacement = {
  kind: "position";
  name: string;
  width: number;
  height: number;
  url: string;
  ref: MapBackgroundRef;
};
export type FrameCopy = {
  source: string;
  space: MapCoordinateSpace;
  layers: VectorLayerDefinition[];
};
export type ImportFile =
  | BackgroundPlacement
  | { kind: "image"; name: string; width: number; height: number; image: CanvasImage }
  | { kind: "geojson"; name: string; collection: MapDocument["collection"]; copy?: FrameCopy };
export type Placement = { scale: number; x: number; y: number; flip: boolean };
export type ImportPlan = {
  base: MapDocument;
  command: MapCommand;
  layerId?: string;
  copiedIds?: string[];
  image?: CanvasImage;
  name: string;
};

export function imageBytes(image: CanvasImage) {
  const binary = atob(image.data);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

export function referencedImages(document: MapDocument, images: CanvasImage[]) {
  const ids = new Set(backgroundsFromDescriptor(document.descriptor).map((bg) => bg.assetId));
  return images.filter((image) => ids.has(image.id));
}

export function fileBounds(file: ImportFile): Extent4 {
  if (file.kind !== "geojson") return [0, 0, file.width, file.height];
  const bounds: Extent4 = [Infinity, Infinity, -Infinity, -Infinity];
  for (const feature of file.collection.features) {
    const box = extentOfGeometry(feature.geometry);
    if (!box) throw Error("Missing geometry");
    bounds[0] = Math.min(box[0], bounds[0]);
    bounds[1] = Math.min(box[1], bounds[1]);
    bounds[2] = Math.max(box[2], bounds[2]);
    bounds[3] = Math.max(box[3], bounds[3]);
  }
  return bounds;
}

export function importSpace(file: ImportFile, bounds: Extent4, geographic: boolean): MapCoordinateSpace {
  if (file.kind !== "geojson") return { kind: "image", extent: bounds, origin: "top-left", units: "pixels" };
  if (geographic) return { kind: "geographic", extent: [-180, -90, 180, 90], projection: "EPSG:4326", wrapX: false };
  const [x, y, r, t] = bounds;
  const pad = Math.max(r - x, t - y, 1) * 0.1;
  return { ...DEFAULT_WORLD_SPACE, extent: [x - pad, y - pad, r + pad, t + pad] };
}

export function frameSize(space: MapCoordinateSpace) {
  const [x, y, r, t] = space.extent;
  const ratio = (r - x) / (t - y);
  return { width: dimension(Math.min(640, 480 * ratio)), height: dimension(Math.min(480, 640 / ratio)) };
}

export const identity: Placement = { scale: 1, x: 0, y: 0, flip: false };
export function fitPlacement(bounds: Extent4, target: MapCoordinateSpace, flip: boolean): Placement {
  const [x, y, r, t] = bounds;
  const [l, b, h, v] = target.extent;
  const scale = Math.min(r > x ? (h - l) / (r - x) : Infinity, t > y ? (v - b) / (t - y) : Infinity);
  const factor = Number.isFinite(scale) ? scale : 1;
  return {
    scale: factor,
    x: (l + h - factor * (x + r)) / 2,
    y: (b + v - (flip ? -1 : 1) * factor * (y + t)) / 2,
    flip,
  };
}

export function transformBounds([x, y, r, t]: Extent4, p: Placement): Extent4 {
  return [x * p.scale + p.x, (p.flip ? -t : y) * p.scale + p.y, r * p.scale + p.x, (p.flip ? -y : t) * p.scale + p.y];
}

export function transformFeatures(features: VectorFeature[], p: Placement) {
  return features.map((f) => ({
    ...f,
    geometry: mapPositions(f.geometry, ([x, y]) => [x * p.scale + p.x, (p.flip ? -y : y) * p.scale + p.y]),
  }));
}

// Snapshot unsaved authored geometry once. Switching the preview destination
// reuses these new IDs, and never carries over the source map's link edits.
export function frameCopy(source: string, document: MapDocument, ids: readonly string[]): ImportFile {
  const selected = new Set(ids);
  const groups = new Map<string, VectorFeature[]>();
  for (const feature of document.collection.features) {
    if (!selected.has(feature.id)) continue;
    const id = feature.properties.daena.layerId;
    if (!groups.has(id)) groups.set(id, []);
    groups.get(id)!.push(feature);
  }
  const layers: VectorLayerDefinition[] = [];
  const features: VectorFeature[] = [];
  for (const layer of [...document.layers].sort((a, b) => a.order - b.order)) {
    const shapes = groups.get(layer.id);
    if (!shapes || layer.kind !== "vector" || !layer.defaultVisible || layer.id === "base") continue;
    const clone: VectorLayerDefinition = { ...structuredClone(layer), id: crypto.randomUUID(), locked: false };
    layers.push(clone);
    features.push(...copyFeaturesForPaste(shapes, 0, 0, clone.id));
  }
  if (!features.length || features.length !== selected.size) throw Error("Choose shapes on visible drawing layers.");
  return {
    kind: "geojson",
    name: layers.length === 1 ? layers[0].name : "Selected shapes",
    collection: { type: "FeatureCollection", features },
    copy: { source, space: structuredClone(coordinateSpaceFromDescriptor(document.descriptor)), layers },
  };
}

export function copyPlacementError(copy: FrameCopy, target: MapCoordinateSpace, p: Placement) {
  if ((copy.space.kind === "geographic") !== (target.kind === "geographic"))
    return "Use a geographic destination only for longitude and latitude. Choose a compatible frame or create a new one.";
  if (target.kind === "geographic" && (p.flip || p.x !== 0 || p.y !== 0 || p.scale !== 1))
    return "Keep the original longitude and latitude when copying geographic shapes.";
  return "";
}

// A multi-layer copy is a single edit in the destination map.
function importLayers(layers: VectorLayerDefinition[], features: VectorFeature[], label: string): MapCommand {
  return {
    kind: "ImportLayer",
    label,
    apply: (doc) => ({
      ...doc,
      layers: [...doc.layers, ...layers],
      collection: {
        type: "FeatureCollection",
        features: [...doc.collection.features, ...features].sort((a, b) => a.id.localeCompare(b.id)),
      },
    }),
    invert: (before) => ({
      kind: "DeleteLayer",
      label: "Undo " + label,
      // The merge sorts by ID. Restore the exact original order too.
      apply: (doc) => ({ ...doc, layers: before.layers, collection: before.collection }),
      invert: () => importLayers(layers, features, label),
    }),
  };
}

export function importName(filename: string) {
  return shortName(filename.replace(/\.[^.]+$/, "").trim() || "Imported map");
}

function shortName(name: string, suffix = "") {
  const encoder = new TextEncoder();
  while (encoder.encode(name + suffix).length > 96) name = Array.from(name).slice(0, -1).join("");
  return name + suffix;
}

export function copyLayers(copy: FrameCopy, target: MapDocument | null, locked: boolean) {
  const layers = target?.layers ?? [];
  const used = new Set(layers.map((layer) => layer.name));
  const order = nextLayerOrder(layers);
  return copy.layers.map((layer, index) => {
    let name = layer.name;
    for (let number = 1; used.has(name); number++)
      name = shortName(layer.name, number === 1 ? " copy" : " copy " + number);
    used.add(name);
    return { ...layer, name, order: order + index, locked };
  });
}

export async function prepareImport(
  file: ImportFile,
  target: MapDocument | null,
  space: MapCoordinateSpace,
  p: Placement,
  locked: boolean,
  opacity: number,
): Promise<ImportPlan> {
  if (![p.scale, p.x, p.y].every(Number.isFinite) || p.scale <= 0)
    throw Error("Enter a positive scale and finite offsets.");
  const copy = file.kind === "geojson" ? file.copy : undefined;
  const name = copy ? shortName(copy.source, " copy") : importName(file.name);
  const base = target ?? blankMap({ x: 0, y: 0, ...frameSize(space) }).document;
  if (!target) {
    const [x, y, r, t] = space.extent;
    base.descriptor = {
      ...base.descriptor,
      coordinateSpace: space,
      defaultView: { center: [(x + r) / 2, (y + t) / 2], zoom: 1, rotation: 0 },
    };
    if (file.kind === "geojson") base.layers = [];
  }
  const actual = coordinateSpaceFromDescriptor(base.descriptor);
  if (copy) {
    const problem = copyPlacementError(copy, actual, p);
    if (problem) throw Error(problem);
  }
  const bounds = transformBounds(fileBounds(file), p);
  const [x, y, r, t] = actual.extent;
  if (
    !bounds.every(Number.isFinite) ||
    bounds[0] < x - 1e-6 ||
    bounds[1] < y - 1e-6 ||
    bounds[2] > r + 1e-6 ||
    bounds[3] > t + 1e-6
  )
    throw Error("The file extends outside this map. Adjust placement or choose a new frame.");
  if (file.kind === "position") {
    const ref = file.ref;
    if (ref.locked || !target) throw Error("Unlock the background before changing its position.");
    return {
      base,
      name: ref.name,
      command: replaceBackgroundCommand(ref.id, { ...ref, extent: bounds, opacity, locked }, ref),
    };
  }
  if (file.kind === "image") {
    const backgrounds = backgroundsFromDescriptor(base.descriptor);
    if (backgrounds.length >= IMAGE_MAX_RASTER_LAYERS) throw Error("This map has reached its image limit.");
    const ref: MapBackgroundRef = {
      id: crypto.randomUUID(),
      assetId: file.image.id,
      name,
      extent: bounds,
      locked,
      visible: true,
      opacity,
      order: nextBackgroundOrder(backgrounds),
    };
    return { base, name, image: file.image, command: addBackgroundCommand(ref) };
  }
  const firstOrder = nextLayerOrder(base.layers);
  const additions = copy
    ? copyLayers(copy, target, locked)
    : [
        {
          ...newVectorLayer(name, undefined, firstOrder),
          id: file.collection.features[0].properties.daena.layerId,
          locked,
        },
      ];
  if (base.layers.length + additions.length > VECTOR_MAX_LAYERS) throw Error("This map has reached its layer limit.");
  const incoming = transformFeatures(file.collection.features, p);
  const layers = encodeLayersField({ ...base, layers: [...base.layers, ...additions] });
  const validated = await project.validateCanvasVectors(base.descriptor, layers, {
    type: "FeatureCollection",
    features: [...base.collection.features, ...incoming],
  });
  const ids = new Set(additions.map((layer) => layer.id));
  const features = validated.features.filter((f) => ids.has(f.properties.daena.layerId));
  if (features.length !== incoming.length) throw Error("The incoming shapes could not be validated.");
  return {
    base,
    name,
    layerId: additions[0].id,
    copiedIds: copy && !locked ? features.map((f) => f.id) : undefined,
    command: importLayers(additions, features, copy ? "Copy from frame" : "Import GeoJSON"),
  };
}
