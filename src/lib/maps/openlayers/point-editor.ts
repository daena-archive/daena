import Feature from "ol/Feature.js";
import type Geometry from "ol/geom/Geometry.js";
import Polygon from "ol/geom/Polygon.js";
import MultiPolygon from "ol/geom/MultiPolygon.js";
import LineString from "ol/geom/LineString.js";
import MultiLineString from "ol/geom/MultiLineString.js";
import MultiPoint from "ol/geom/MultiPoint.js";
import Point from "ol/geom/Point.js";
import SimpleGeometry from "ol/geom/SimpleGeometry.js";
import Modify from "ol/interaction/Modify.js";
import { unByKey } from "ol/Observable.js";
import type VectorSource from "ol/source/Vector.js";
import { outlineIssue } from "./outline";

export type VertexState = { chosen: boolean; removable: boolean; message: string };

// Stop the active pointer sequence so a later pointerup cannot commit a
// cancelled drag. The next pointerdown starts a fresh Modify operation.
export class PointModify extends Modify {
  stopDrag() {
    this.handlingDownUpSequence = false;
    this.setActive(false);
    this.setActive(true);
  }
}

export function editVertices(
  feature: Feature<Geometry>,
  modify: PointModify,
  overlay: VectorSource,
  report: (state: VertexState | null) => void,
  commit: () => void,
) {
  const handles = new Feature(new MultiPoint([]));
  handles.set("kind", "vertices");
  const marker = new Feature<Point>();
  marker.set("kind", "picked-vertex");
  overlay.addFeatures([handles, marker]);
  let chosen: number[] | undefined;
  let before: Geometry | undefined;

  function refresh() {
    const geometry = feature.getGeometry();
    if (geometry instanceof SimpleGeometry) {
      handles.setGeometry(new MultiPoint(geometry.getFlatCoordinates().slice(), geometry.getLayout()));
    }
  }

  function clear(message = "") {
    chosen = undefined;
    marker.setGeometry(undefined);
    report({ chosen: false, removable: false, message });
  }

  function cancel() {
    if (!before) return false;
    modify.stopDrag();
    feature.setGeometry(before);
    before = undefined;
    clear("Point edit cancelled.");
    return true;
  }

  const listeners = [
    feature.on("change", refresh),
    modify.on("modifystart", () => {
      before = feature.getGeometry()?.clone();
      clear();
    }),
    modify.on("modifyend", () => {
      const geometry = feature.getGeometry();
      const issue = geometry && outlineIssue(geometry);
      if (issue && before) {
        feature.setGeometry(before);
        before = undefined;
        clear(issue.message + " Edit reverted.");
        return;
      }
      before = undefined;
      clear();
      commit();
    }),
  ];
  refresh();
  clear();

  return {
    pick(coordinate: number[], tolerance: number) {
      const geometry = feature.getGeometry();
      if (!geometry || before) return;
      let nearest = tolerance * tolerance;
      let candidate: number[] | undefined;
      let removable = false;
      const visit = (coordinates: number[][], minimum: number) => {
        for (const position of coordinates) {
          const distance = (position[0] - coordinate[0]) ** 2 + (position[1] - coordinate[1]) ** 2;
          if (distance > nearest) continue;
          nearest = distance;
          candidate = position;
          removable = coordinates.length > minimum;
        }
      };
      if (geometry instanceof Polygon) geometry.getCoordinates().forEach((path) => visit(path, 4));
      if (geometry instanceof MultiPolygon)
        geometry
          .getCoordinates()
          .flat()
          .forEach((path) => visit(path, 4));
      if (geometry instanceof LineString) visit(geometry.getCoordinates(), 2);
      if (geometry instanceof MultiLineString) geometry.getCoordinates().forEach((path) => visit(path, 2));
      if (!candidate) return clear();
      chosen = candidate;
      marker.setGeometry(new Point(chosen));
      report({
        chosen: true,
        removable,
        message: removable
          ? "Point selected"
          : geometry.getType().endsWith("Polygon")
            ? "A ring needs three points."
            : "A line needs two points.",
      });
    },
    remove() {
      if (chosen && !modify.removePoint(chosen)) clear("This point cannot be removed.");
    },
    cancel,
    dispose() {
      unByKey(listeners);
      overlay.removeFeature(marker);
      overlay.removeFeature(handles);
      report(null);
    },
  };
}
