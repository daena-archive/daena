import type { MapBackgroundRef, MapCoordinateSpace } from "../../../../packages/plugin-sdk/src/maps";
import { IMAGE_MAX_RASTER_LAYERS, VECTOR_MAX_LAYERS } from "../../../../packages/plugin-sdk/src/maps";
import { project } from "$lib/project/client";
import {
  addBackgroundCommand,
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
export type ImportFile =
  | BackgroundPlacement
  | { kind: "image"; name: string; width: number; height: number; image: CanvasImage }
  | { kind: "geojson"; name: string; collection: MapDocument["collection"] };
export type Placement = { scale: number; x: number; y: number; flip: boolean };
export type ImportPlan = {
  base: MapDocument;
  command: MapCommand;
  layerId?: string;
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

// One file occupies one history entry. Undo removes exactly the layer and its
// imported shapes, even if another layer was active at import time.
function importLayer(layer: VectorLayerDefinition, features: VectorFeature[]): MapCommand {
  return {
    kind: "ImportLayer",
    label: "Import GeoJSON",
    apply: (doc) => ({
      ...doc,
      layers: [...doc.layers, layer],
      collection: {
        type: "FeatureCollection",
        features: [...doc.collection.features, ...features].sort((a, b) => a.id.localeCompare(b.id)),
      },
    }),
    invert: () => ({
      kind: "DeleteLayer",
      label: "Undo GeoJSON import",
      apply: (doc) => ({
        ...doc,
        layers: doc.layers.filter((l) => l.id !== layer.id),
        collection: {
          type: "FeatureCollection",
          features: doc.collection.features.filter((f) => f.properties.daena.layerId !== layer.id),
        },
      }),
      invert: () => importLayer(layer, features),
    }),
  };
}

export function importName(filename: string) {
  let name = filename.replace(/\.[^.]+$/, "").trim() || "Imported map";
  const encoder = new TextEncoder();
  while (encoder.encode(name).length > 96) name = Array.from(name).slice(0, -1).join("");
  return name;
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
  const name = importName(file.name);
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
  if (base.layers.length >= VECTOR_MAX_LAYERS) throw Error("This map has reached its layer limit.");
  const layer = newVectorLayer(name, undefined, nextLayerOrder(base.layers));
  layer.id = file.collection.features[0].properties.daena.layerId;
  layer.locked = locked;
  const incoming = transformFeatures(file.collection.features, p);
  const layers = encodeLayersField({ ...base, layers: [...base.layers, layer] });
  const validated = await project.validateCanvasVectors(base.descriptor, layers, {
    type: "FeatureCollection",
    features: [...base.collection.features, ...incoming],
  });
  const features = validated.features.filter((f) => f.properties.daena.layerId === layer.id);
  if (features.length !== incoming.length) throw Error("The imported layer could not be validated.");
  return { base, name, layerId: layer.id, command: importLayer(layer, features) };
}
