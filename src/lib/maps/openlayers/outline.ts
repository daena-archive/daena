import { boundingExtent } from "ol/extent.js";
import type Geometry from "ol/geom/Geometry.js";
import LineString from "ol/geom/LineString.js";
import MultiLineString from "ol/geom/MultiLineString.js";
import Polygon from "ol/geom/Polygon.js";
import MultiPolygon from "ol/geom/MultiPolygon.js";
import RBush from "ol/structs/RBush.js";

type Edge = { a: number[]; b: number[]; ring: number[][]; index: number };
export type OutlineIssue = { message: string; segments: number[][][] };

function side(a: number[], b: number[], c: number[]) {
  return Math.sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]));
}

// Called only for overlapping bounding boxes. Adjacent edges may share their
// endpoint but must not double back along the same segment.
function intersects(edge: Edge, other: Edge) {
  const { a, b, ring, index } = edge;
  const { a: c, b: d } = other;
  if (ring === other.ring && (index === other.index + 1 || (index === ring.length - 2 && other.index === 0))) {
    const [prev, joint, next] = index === other.index + 1 ? [c, a, b] : [a, b, d];
    return (
      side(prev, joint, next) === 0 &&
      (prev[0] - joint[0]) * (next[0] - joint[0]) + (prev[1] - joint[1]) * (next[1] - joint[1]) > 0
    );
  }
  return side(a, b, c) * side(a, b, d) <= 0 && side(c, d, a) * side(c, d, b) <= 0;
}

// Work in the same projected coordinates the author sees. Lines can cross
// themselves. A region must have a simple boundary and disjoint interior holes.
export function checkPaths(paths: number[][][], closed: boolean): OutlineIssue | null {
  const edges = new RBush<Edge>();
  for (const ring of paths) {
    if (ring.length < (closed ? 4 : 2))
      return {
        message: closed ? "Keep at least three points in each ring." : "Keep at least two points in a line.",
        segments: [ring],
      };
    for (let index = 0; index < ring.length - 1; index++) {
      const a = ring[index],
        b = ring[index + 1];
      if (a[0] === b[0] && a[1] === b[1]) return { message: "Two consecutive points coincide.", segments: [[a, b]] };
      if (!closed) continue;
      const edge = { a, b, ring, index };
      const extent = boundingExtent([a, b]);
      const hit = edges.getInExtent(extent).find((other) => intersects(edge, other));
      if (hit)
        return {
          message:
            hit.ring === ring ? `Edges ${hit.index + 1} and ${index + 1} cross or overlap.` : "Rings cross or touch.",
          segments: [
            [hit.a, hit.b],
            [a, b],
          ],
        };
      edges.insert(extent, edge);
    }
  }
  if (closed && paths.length > 1) {
    const shell = new Polygon([paths[0]]);
    const holes = paths.slice(1).map((path) => new Polygon([path]));
    for (const [i, hole] of holes.entries()) {
      const point = hole.getFirstCoordinate();
      if (
        !shell.containsXY(point[0], point[1]) ||
        holes.some((other) => other !== hole && other.containsXY(point[0], point[1]))
      ) {
        return { message: "Keep holes inside the outline and separate from other holes.", segments: [paths[i + 1]] };
      }
    }
  }
  return null;
}

export function outlineIssue(geometry: Geometry): OutlineIssue | null {
  if (geometry instanceof MultiPolygon) {
    for (const polygon of geometry.getCoordinates()) {
      const issue = checkPaths(polygon, true);
      if (issue) return issue;
    }
  }
  if (geometry instanceof Polygon) return checkPaths(geometry.getCoordinates(), true);
  if (geometry instanceof LineString) return checkPaths([geometry.getCoordinates()], false);
  if (geometry instanceof MultiLineString) return checkPaths(geometry.getCoordinates(), false);
  return null;
}
