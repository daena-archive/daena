import { CommandStack, createMapDocument, encodeLayersField, newVectorLayer, type MapDocument } from "../editor";
import type { CanvasImage } from "./imports";
import {
  DEFAULT_WORLD_SPACE,
  backgroundsFromDescriptor,
  coordinateSpaceFromDescriptor,
} from "../editor/coordinate-space";
import { BASE_LAYER_ID, DEFAULT_VECTOR_LAYER_STYLE, type VectorFeature } from "../native-vector/types";

export type CanvasMap = {
  id: string;
  name: string;
  coordinateSpace: import("../../../../packages/plugin-sdk/src/maps").MapCoordinateSpace;
  archiveRevision: string | null;
  canvases: string[];
};

export type Rect = { x: number; y: number; width: number; height: number };
export type Frame = Rect & { id: string; mapId: string };
export type Layout = { schemaVersion: 1; frames: Frame[] };
export type CanvasSave = {
  canvasId: string;
  name: string;
  expectedRevision: string | null;
  layout: Layout;
  newMaps: ReturnType<typeof mapInput>[];
};

export function mapInput(id: string, name: string, { document }: CommandStack, images: CanvasImage[] = []) {
  return {
    id,
    name,
    descriptor: document.descriptor,
    images,
    collection: document.collection,
    layers: encodeLayersField(document),
  };
}

// Only initial creation chooses the extent. Changing a frame never changes its map.
export function blankMap({ width, height }: Rect) {
  return new CommandStack(
    createMapDocument({
      descriptor: {
        schemaVersion: 1,
        provider: { id: "daena-openlayers", adapterVersion: 1, sourceFormat: "daena-geojson" },
        sourceAssetId: crypto.randomUUID(),
        previewAssetId: null,
        coordinateSpace: { ...DEFAULT_WORLD_SPACE, extent: [0, 0, width, height] },
        backgrounds: [],
        defaultView: { center: [width / 2, height / 2], zoom: 1, rotation: 0 },
        settings: { snapEnabled: true, grid: null },
      },
      layers: [newVectorLayer("Drawing 1")],
      collection: { type: "FeatureCollection", features: [] },
    }),
  );
}

export const clamp = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
export const dimension = (value: number) => clamp(Math.round(value), 120, 8192);
export const position = (value: number) => clamp(Math.round(value), -10_000_000, 10_000_000);
export type Camera = { x: number; y: number; scale: number };

export function fit(frames: Frame[], width: number, height: number): Camera {
  if (!frames.length || !width || !height) return { x: 0, y: 0, scale: 1 };
  const left = Math.min(...frames.map((f) => f.x));
  const top = Math.min(...frames.map((f) => f.y));
  const right = Math.max(...frames.map((f) => f.x + f.width));
  const bottom = Math.max(...frames.map((f) => f.y + f.height));
  const scale = clamp(Math.min((width - 80) / (right - left), (height - 168) / (bottom - top)), 0.000001, 1.5);
  return { x: (width - (right + left) * scale) / 2, y: (height - (bottom + top) * scale) / 2, scale };
}

// The edit view has its own camera. Reserve a gutter for the surrounding
// board, with more room on the side occupied by neighboring maps.
export function editCamera(frame: Frame, frames: Frame[], width: number, height: number): Camera {
  if (!width || !height) return { x: 0, y: 0, scale: 1 };
  const left = frames.some((f) => f.x < frame.x);
  const right = frames.some((f) => f.x > frame.x);
  const gutter = left && right ? 0.39 : left || right ? 0.32 : 0.12;
  const scale = Math.max(
    0.000001,
    Math.min(
      (width - Math.min(width * gutter, Math.max(104, width - 500), 440)) / frame.width,
      (height - Math.min(height * 0.35, 140)) / frame.height,
    ),
  );
  const origin = left === right ? 0.5 : left ? 0.8 : 0.2;
  return {
    x: (width - frame.width * scale) * origin - frame.x * scale,
    y: (height - frame.height * scale) / 2 - frame.y * scale,
    scale,
  };
}

function path(geometry: VectorFeature["geometry"], radius: number) {
  const point = ([x, y]: number[]) =>
    `M${x - radius},${y}a${radius},${radius} 0 1,0 ${2 * radius},0a${radius},${radius} 0 1,0 ${-2 * radius},0`;
  const line = (coordinates: number[][]) => "M" + coordinates.join("L");
  const polygon = (rings: number[][][]) => rings.map((ring) => line(ring) + "Z").join("");
  switch (geometry.type) {
    case "Point":
      return point(geometry.coordinates);
    case "MultiPoint":
      return geometry.coordinates.map(point).join("");
    case "LineString":
      return line(geometry.coordinates);
    case "MultiLineString":
      return geometry.coordinates.map(line).join("");
    case "Polygon":
      return polygon(geometry.coordinates);
    case "MultiPolygon":
      return geometry.coordinates.map(polygon).join("");
  }
}

// Bounded, non-interactive outlines. No OpenLayers instance or editable source.
export function preview(
  { descriptor, collection, layers }: MapDocument,
  urls: ReadonlyMap<string, string> = new Map(),
) {
  const space = coordinateSpaceFromDescriptor(descriptor);
  const [x, y, right, top] = space.extent;
  const down = space.kind === "image";
  const images = backgroundsFromDescriptor(descriptor)
    .sort((a, b) => a.order - b.order)
    .flatMap((bg) => {
      const url = urls.get(bg.assetId);
      if (!url || !bg.visible) return [];
      const [left, min, right, max] = bg.extent;
      return [{ url, x: left, y: down ? min : -max, width: right - left, height: max - min, opacity: bg.opacity }];
    });
  const byId = new Map(layers.map((layer) => [layer.id, layer]));
  // Older imports can have base geography outside the authored layer list.
  const base = { kind: "vector", defaultVisible: true, style: DEFAULT_VECTOR_LAYER_STYLE, order: -1, opacity: 1 };
  const paths = collection.features
    .slice(0, 500)
    .flatMap((feature) => {
      const props = feature.properties.daena;
      const layer = byId.get(props.layerId) ?? (props.layerId === BASE_LAYER_ID ? base : undefined);
      if (!layer?.defaultVisible || layer.kind !== "vector") return [];
      const style = { ...layer.style, ...props.style };
      return [
        {
          order: layer.order,
          opacity: layer.opacity,
          style,
          fill: feature.geometry.type.includes("Line") ? "none" : style.fill,
          d: path(feature.geometry, (right - x) * 0.006),
        },
      ];
    })
    .sort((a, b) => a.order - b.order);
  return {
    paths,
    images,
    down,
    viewBox: [x, down ? y : -top, right - x, top - y].join(" "),
    limited: collection.features.length > 500,
  };
}
