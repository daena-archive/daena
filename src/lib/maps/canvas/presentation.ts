import CanvasImmediateRenderer from "ol/render/canvas/Immediate.js";
import type { MapDocument } from "../editor";
import {
  authoredExtentToViewExtent,
  backgroundsFromDescriptor,
  coordinateSpaceFromDescriptor,
  extentOf,
} from "../editor/coordinate-space";
import {
  BASE_LAYER_ID,
  featureLayerId,
  isVectorLayer,
  type VectorFeature,
  type MapLayerDefinition,
} from "../native-vector/types";
import { IMAGE_MAX_PIXELS } from "../../../../packages/plugin-sdk/src/maps";
import { IMPLICIT_BASE_LAYER } from "../openlayers/layer-registry";
import { createFeatureCodec } from "../openlayers/feature-codec";
import { projectionFromCoordinateSpace } from "../openlayers/projection";
import { nativeFeatureStyle } from "../openlayers/style-factory";
import type { CanvasMap, Rect } from "./model";

type Space = CanvasMap["coordinateSpace"];
type Context = CanvasRenderingContext2D;
export type SheetFrame = {
  id: string;
  name: string;
  unavailable: boolean;
  load: () => Promise<MapDocument>;
  image: (id: string) => Promise<Blob>;
};
export type SheetOptions = {
  title: string;
  portrait: boolean;
  stacked: boolean;
  titles: boolean;
  legends: boolean;
  scales: boolean;
  north: boolean;
  labels: boolean;
  backgrounds: boolean;
};
export const MAX_FRAMES = 4;
const ratio = 300 / 96;
const ink = "#203a38";
const rule = "#9bada9";

export function pageSize(portrait: boolean) {
  return portrait ? { width: 2480, height: 3508 } : { width: 3508, height: 2480 };
}

// Use the authored axis, never the size of a frame on the board. Longitude
// degrees avoid implying a constant ground distance across latitudes.
export function scaleBar(space: Space, unitsPerPixel: number) {
  let unit = space.kind === "image" ? "px" : space.kind === "geographic" ? "°" : space.units.label;
  let step = unitsPerPixel;
  if (space.kind === "world" && space.units.metresPerUnit) {
    step *= space.units.metresPerUnit;
    unit = "m";
    if (step * 100 >= 1000) {
      step /= 1000;
      unit = "km";
    }
  }
  const max = step * 100;
  const power = 10 ** Math.floor(Math.log10(max));
  const value = (max >= 5 * power ? 5 : max >= 2 * power ? 2 : 1) * power;
  return { width: value / step, label: String(Number(value.toPrecision(6))) + (unit === "°" ? "" : " ") + unit };
}

function legend(ctx: Context, layers: MapLayerDefinition[], box: Rect) {
  let x = box.x,
    y = box.y + 13;
  ctx.font = "11px system-ui";
  for (const layer of layers) {
    const width = ctx.measureText(layer.name).width + 24;
    if (x + width > box.x + box.width) {
      x = box.x;
      y += 18;
    }
    if (y > box.y + box.height || width > box.width)
      throw Error("The legend is too large. Shorten layer names, use fewer frames or turn off legends.");
    ctx.save();
    const base = layer.id === BASE_LAYER_ID;
    const style = isVectorLayer(layer) && !base ? layer.style : null;
    ctx.fillStyle = style?.fill ?? (base ? "#c9a96e" : "#dae0df");
    ctx.globalAlpha = layer.opacity * (style?.fillOpacity ?? 1);
    ctx.fillRect(x, y - 9, 16, 9);
    ctx.strokeStyle = style?.stroke ?? (base ? "#8a7048" : rule);
    ctx.globalAlpha = layer.opacity * (style?.strokeOpacity ?? 1);
    ctx.setLineDash(style?.strokeDash ?? []);
    ctx.strokeRect(x, y - 9, 16, 9);
    ctx.restore();
    ctx.fillStyle = ink;
    ctx.fillText(layer.name, x + 22, y);
    x += width + 12;
  }
}

function annotations(
  ctx: Context,
  space: Space,
  scale: number,
  box: Rect,
  options: SheetOptions,
  layers: MapLayerDefinition[],
) {
  const right = box.x + box.width;
  if (options.north && space.kind === "geographic") {
    ctx.save();
    ctx.translate(right - 16, box.y + 10);
    ctx.fillStyle = "#ffffffed";
    ctx.fillRect(-14, -8, 28, 42);
    ctx.fillStyle = ink;
    ctx.font = "bold 11px system-ui";
    ctx.textAlign = "center";
    ctx.fillText("N", 0, 4);
    ctx.beginPath();
    ctx.moveTo(0, 7);
    ctx.lineTo(7, 29);
    ctx.lineTo(0, 24);
    ctx.lineTo(-7, 29);
    ctx.fill();
    ctx.restore();
  }
  const y = box.y + box.height + 8;
  if (options.scales) {
    const bar = scaleBar(space, 1 / scale);
    ctx.fillStyle = ink;
    ctx.fillRect(right - bar.width, y + 16, bar.width, 1);
    ctx.fillRect(right - bar.width, y + 13, 1, 6);
    ctx.fillRect(right - 1, y + 13, 1, 6);
    ctx.textAlign = "right";
    ctx.font = "600 11px system-ui";
    ctx.fillText(bar.label, right, y + 10, 120);
    ctx.textAlign = "left";
  }
  if (options.legends) legend(ctx, layers, { x: box.x, y, width: box.width - (options.scales ? 132 : 0), height: 36 });
}

async function paintMap(ctx: Context, frame: SheetFrame, box: Rect, options: SheetOptions, signal: AbortSignal) {
  const doc = await frame.load();
  signal.throwIfAborted();
  const space = coordinateSpaceFromDescriptor(doc.descriptor);
  const extent = extentOf(space);
  const [left, bottom, right, top] = extent;
  const scale = Math.min(box.width / (right - left), box.height / (top - bottom));
  const w = (right - left) * scale,
    h = (top - bottom) * scale;
  const x = box.x + (box.width - w) / 2,
    y = box.y + (box.height - h) / 2;
  const features = new Map<string, VectorFeature[]>();
  for (const f of doc.collection.features) {
    const id = featureLayerId(f);
    if (!features.has(id)) features.set(id, []);
    features.get(id)!.push(f);
  }
  const layers = [...doc.layers];
  if (features.has(BASE_LAYER_ID) && !layers.some((layer) => layer.id === BASE_LAYER_ID)) {
    layers.push(IMPLICIT_BASE_LAYER);
  }
  const visible = layers
    .filter((l) => l.defaultVisible && l.opacity > 0 && (!isVectorLayer(l) || features.has(l.id)))
    .sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
  const vectors = visible.filter(isVectorLayer);
  const codec = createFeatureCodec(space, projectionFromCoordinateSpace(space));
  ctx.fillStyle = "#f5f6f3";
  ctx.fillRect(box.x, box.y, box.width, box.height);
  ctx.save();
  ctx.beginPath();
  ctx.rect(x, y, w, h);
  ctx.clip();
  ctx.fillStyle = "white";
  ctx.fillRect(x, y, w, h);
  async function raster(id: string, bounds: readonly number[], opacity: number) {
    const blob = await frame.image(id);
    signal.throwIfAborted();
    const url = URL.createObjectURL(blob);
    try {
      const image = new Image();
      image.src = url;
      await image.decode();
      signal.throwIfAborted();
      if (image.naturalWidth * image.naturalHeight > IMAGE_MAX_PIXELS)
        throw Error("Image exceeds the map pixel limit.");
      const [l, b, r, t] = authoredExtentToViewExtent(bounds, space);
      ctx.globalAlpha = opacity;
      ctx.drawImage(image, x + (l - left) * scale, y + (top - t) * scale, (r - l) * scale, (t - b) * scale);
      ctx.globalAlpha = 1;
    } finally {
      URL.revokeObjectURL(url);
    }
  }
  async function drawVectors(target: Context, list: VectorFeature[], dx: number, dy: number) {
    const k = scale * ratio;
    const renderer = new CanvasImmediateRenderer(
      target,
      ratio,
      extent,
      [k, 0, 0, -k, x * ratio - left * k - dx, y * ratio + top * k - dy],
      0,
    );
    for (let start = 0; start < list.length; start += 250) {
      if (start) await new Promise((resolve) => setTimeout(resolve, 0));
      signal.throwIfAborted();
      const batch = codec.readOlFeatures({ type: "FeatureCollection", features: list.slice(start, start + 250) });
      for (const f of batch) {
        const style = nativeFeatureStyle(f, vectors, {
          selected: false,
          hovered: false,
          labelsVisible: options.labels,
          zoom: Math.max(0, Math.log2(w / 256)),
        });
        if (style) renderer.drawFeature(f, style);
      }
    }
  }
  if (options.backgrounds) {
    for (const bg of backgroundsFromDescriptor(doc.descriptor).sort((a, b) => a.order - b.order)) {
      if (bg.visible && bg.opacity > 0) await raster(bg.assetId, bg.extent, bg.opacity);
    }
  }
  for (const layer of visible) {
    ctx.save();
    ctx.globalCompositeOperation = layer.blendMode === "normal" ? "source-over" : layer.blendMode;
    if (!isVectorLayer(layer)) {
      await raster(layer.rasterAssetId, extent, layer.opacity);
    } else {
      ctx.resetTransform();
      const list = features.get(layer.id)!;
      if (layer.opacity === 1 && layer.blendMode === "normal") {
        await drawVectors(ctx, list, 0, 0);
      } else {
        // Composite a translucent layer once so overlapping shapes, markers
        // and label halos do not accumulate extra opacity.
        const tile = document.createElement("canvas");
        const dx = Math.floor(x * ratio),
          dy = Math.floor(y * ratio);
        tile.width = Math.ceil((x + w) * ratio) - dx;
        tile.height = Math.ceil((y + h) * ratio) - dy;
        try {
          const target = tile.getContext("2d");
          if (!target) throw Error("Could not allocate a map layer.");
          await drawVectors(target, list, dx, dy);
          signal.throwIfAborted();
          ctx.globalAlpha = layer.opacity;
          ctx.drawImage(tile, dx, dy);
        } finally {
          tile.width = 0;
        }
      }
    }
    signal.throwIfAborted();
    ctx.restore();
  }
  ctx.restore();
  ctx.strokeStyle = rule;
  ctx.lineWidth = 0.6;
  ctx.strokeRect(box.x, box.y, box.width, box.height);
  annotations(ctx, space, scale, box, options, visible);
}

export async function paintSheet(
  canvas: HTMLCanvasElement,
  frames: SheetFrame[],
  options: SheetOptions,
  signal: AbortSignal,
) {
  if (!frames.length || frames.length > MAX_FRAMES || frames.some((f) => f.unavailable))
    throw Error("Choose one to four available frames.");
  signal.throwIfAborted();
  const size = pageSize(options.portrait);
  canvas.width = size.width;
  canvas.height = size.height;
  const ctx = canvas.getContext("2d", { alpha: false });
  if (!ctx) throw Error("The page could not be allocated. Close other maps and try again.");
  const width = size.width / ratio,
    height = size.height / ratio;
  ctx.scale(ratio, ratio);
  ctx.fillStyle = "white";
  ctx.fillRect(0, 0, width, height);
  const margin = 38,
    gap = 26;
  let top = margin;
  if (options.title.trim()) {
    ctx.fillStyle = ink;
    ctx.font = "bold 30px Georgia, serif";
    ctx.fillText(options.title.trim(), margin, top + 25, width - 2 * margin);
    ctx.fillRect(margin, top + 40, width - 2 * margin, 1.5);
    top += 60;
  }
  const cols = frames.length === 1 || (frames.length === 2 && options.stacked) ? 1 : 2;
  const rows = Math.ceil(frames.length / cols);
  const widthPerFrame = (width - 2 * margin - (cols - 1) * gap) / cols;
  const heightPerFrame = (height - top - margin - (rows - 1) * gap) / rows;
  for (const [i, frame] of frames.entries()) {
    // Give the first of three maps the space of two cells.
    const primary = frames.length === 3 && i === 0;
    const slot = frames.length === 3 && i > 0 ? (options.portrait ? i + 1 : 2 * i - 1) : i;
    const x = margin + (slot % cols) * (widthPerFrame + gap);
    const y = top + Math.floor(slot / cols) * (heightPerFrame + gap);
    const cellWidth = primary && options.portrait ? width - 2 * margin : widthPerFrame;
    const cellHeight = primary && !options.portrait ? height - top - margin : heightPerFrame;
    const heading = options.titles ? 29 : 0;
    const footer = options.legends ? 44 : options.scales ? 30 : 0;
    if (options.titles) {
      ctx.fillStyle = ink;
      ctx.font = "600 16px system-ui";
      ctx.fillText(frame.name, x, y + 17, cellWidth);
    }
    await paintMap(
      ctx,
      frame,
      { x, y: y + heading, width: cellWidth, height: cellHeight - heading - footer },
      options,
      signal,
    );
    signal.throwIfAborted();
  }
}
