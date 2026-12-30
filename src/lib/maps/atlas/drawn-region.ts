import { featureCollection, polygon } from "@turf/helpers";
import intersect from "@turf/intersect";
import type { VectorFeature } from "../native-vector/types.ts";

type Region = Extract<VectorFeature["geometry"], { type: "Polygon" | "MultiPolygon" }>;

// OpenLayers draws in continuous world copies. Clip before wrapping so a short
// edge from 179 to 181 never becomes an edge across the entire saved world.
export function drawnRegion(geometry: Region): Region | null {
  const pieces: number[][][][] = [];
  const polygons = geometry.type === "Polygon" ? [geometry.coordinates] : geometry.coordinates;
  for (const rings of polygons) {
    let west = Infinity;
    let east = -Infinity;
    for (const ring of rings) {
      for (const [x] of ring) {
        west = Math.min(west, x);
        east = Math.max(east, x);
      }
    }
    if (!Number.isFinite(east - west) || east - west > 180) return null;
    const offset = 360 * Math.floor((west + 180) / 360);
    const shifted = rings.map((ring) => ring.map(([x, y]) => [x - offset, y]));
    if (east - offset <= 180) {
      pieces.push(shifted);
      continue;
    }
    try {
      const shape = polygon(shifted);
      for (const left of [-180, 180]) {
        const right = left + 360;
        const box = polygon([
          [
            [left, -90],
            [right, -90],
            [right, 90],
            [left, 90],
            [left, -90],
          ],
        ]);
        const clipped = intersect(featureCollection([shape, box]))?.geometry;
        if (!clipped) return null;
        const parts = clipped.type === "Polygon" ? [clipped.coordinates] : clipped.coordinates;
        for (const part of parts) {
          pieces.push(part.map((ring) => ring.map(([x, y]) => [x - (left + 180), y])));
        }
      }
    } catch {
      return null;
    }
  }
  if (!pieces.length) return null;
  return pieces.length === 1
    ? { type: "Polygon", coordinates: pieces[0] }
    : { type: "MultiPolygon", coordinates: pieces };
}
