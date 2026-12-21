import Feature from "ol/Feature.js";
import LineString from "ol/geom/LineString.js";
import MultiLineString from "ol/geom/MultiLineString.js";
import SimpleGeometry from "ol/geom/SimpleGeometry.js";
import { unByKey } from "ol/Observable.js";
import type { EventsKey } from "ol/events.js";
import type MultiPolygon from "ol/geom/MultiPolygon.js";
import Point from "ol/geom/Point.js";
import type Polygon from "ol/geom/Polygon.js";
import type Geometry from "ol/geom/Geometry.js";
import Draw from "ol/interaction/Draw.js";
import { createBox } from "ol/interaction/Draw.js";
import DragBox from "ol/interaction/DragBox.js";
import { editVertices, PointModify, type VertexState } from "./point-editor";
import { checkPaths } from "./outline";
import Text from "ol/style/Text.js";
import Select from "ol/interaction/Select.js";
import Snap from "ol/interaction/Snap.js";
import Translate from "ol/interaction/Translate.js";
import VectorLayer from "ol/layer/Vector.js";
import VectorSource from "ol/source/Vector.js";
import type Map from "ol/Map.js";
import type View from "ol/View.js";
import CircleStyle from "ol/style/Circle.js";
import Fill from "ol/style/Fill.js";
import Stroke from "ol/style/Stroke.js";
import Style from "ol/style/Style.js";
import { altKeyOnly, noModifierKeys, platformModifierKeyOnly, singleClick } from "ol/events/condition.js";
import type { MapCoordinateSpace } from "../../../../packages/plugin-sdk/src/maps";
import {
  formatMeasurement,
  pathLength,
  pointDistance,
  polygonArea,
  unitsForCoordinateSpace,
} from "../editor/measurement";
import { viewToAuthored } from "../editor/coordinate-space";
import type { SpatialExtent } from "../editor/spatial-index";
import { closestHitOnLine, isClosedPath, traceSubpath, type PathHit } from "../editor/trace";
import { kindForDrawMode, simplifyFreehandGeometry } from "../native-vector/geometry";
import {
  BASE_LAYER_ID,
  layerAcceptsEdits,
  layerIsSelectable,
  layerIsVisible,
  type VectorDrawMode,
  type VectorLayerDefinition,
} from "../native-vector/types";
import type { FeatureCodec } from "./feature-codec";
import type { LayerRegistry } from "./layer-registry";

export type SnapOptions = {
  enabled: boolean;
  vertex: boolean;
  edge: boolean;
  intersection: boolean;
};

export type MeasureReadout = {
  label: string;
  point?: [number, number];
};

export type SketchProgress = { points: number; canFinish: boolean; issue?: string };

export type DrawingControls = {
  isPanning: () => boolean;
  onSketch: (progress: SketchProgress | null) => void;
  onVertex: (state: VertexState | null) => void;
  onOverlaps: (ids: string[]) => void;
  onDrawn: (id: string) => void;
  onEditPoints: (id: string) => void;
};

export type InteractionManager = {
  select: Select;
  configureMode: (mode: VectorDrawMode) => void;
  setActiveLayerId: (layerId: string | null) => void;
  setSnapOptions: (options: SnapOptions) => void;
  clearMeasure: () => void;
  clearSelection: () => void;
  dispose: () => void;
  currentMode: () => VectorDrawMode;
  hasSketch: () => boolean;
  finishSketch: () => void;
  undoPoint: () => void;
  removeVertex: () => void;
  cancelVertexDrag: () => boolean;
  clearSnap: () => void;
  pauseSketchSnap: (paused: boolean) => void;
  cancelSketch: () => void;
};

const DEFAULT_SNAP: SnapOptions = { enabled: true, vertex: true, edge: true, intersection: true };

function isMeasureMode(mode: VectorDrawMode): boolean {
  return mode === "measure-distance" || mode === "measure-length" || mode === "measure-area";
}

function isDrawMode(mode: VectorDrawMode): mode is "point" | "linestring" | "polygon" | "rectangle" | "freehand" {
  return mode === "point" || mode === "linestring" || mode === "polygon" || mode === "rectangle" || mode === "freehand";
}

type TraceTarget = { path: number[][]; closed: boolean; hit: PathHit };

function olTracePaths(geometry: Geometry): Array<{ path: number[][]; closed: boolean }> {
  const type = geometry.getType();
  if (type === "LineString") {
    const path = (geometry as LineString).getCoordinates();
    return [{ path, closed: isClosedPath(path) }];
  }
  if (type === "MultiLineString") {
    return (geometry as MultiLineString).getCoordinates().map((path) => ({ path, closed: isClosedPath(path) }));
  }
  if (type === "Polygon") {
    const ring = (geometry as Polygon).getLinearRing(0)?.getCoordinates() ?? [];
    return ring.length >= 2 ? [{ path: ring, closed: true }] : [];
  }
  if (type === "MultiPolygon") {
    return (geometry as MultiPolygon)
      .getPolygons()
      .map((polygon) => polygon.getLinearRing(0)?.getCoordinates() ?? [])
      .filter((ring) => ring.length >= 2)
      .map((path) => ({ path, closed: true }));
  }
  return [];
}

export function createInteractionManager(options: {
  map: Map;
  view: View;
  registry: LayerRegistry;
  codec: FeatureCodec;
  coordinateSpace: MapCoordinateSpace;
  getActiveLayerId: () => string | null;
  getPickArmed: () => boolean;
  readOnly: boolean;
  onSourceCommitted: () => void;
  drawingControls?: DrawingControls;
  onSelectionChange: () => void;
  onMeasureReadout?: (readout: MeasureReadout | null) => void;
  onDiagnostic?: (code: string, detail: string) => void;
  allowLockedBoxSelection?: boolean;
}): InteractionManager {
  const { map, view, registry, codec } = options;
  let currentMode: VectorDrawMode = "static";
  let activeLayerId = options.getActiveLayerId();
  let draw: Draw | null = null;
  let drawing = false;
  let sketchListener: EventsKey | undefined;
  let progress: SketchProgress | null = null;
  const controls = options.drawingControls;

  let vertices: ReturnType<typeof editVertices> | undefined;
  let startPoint: Feature<Point> | undefined;
  let invalidEdges: Feature<MultiLineString> | undefined;
  function clearInvalidEdges() {
    if (invalidEdges) overlaySource.removeFeature(invalidEdges);
    invalidEdges = undefined;
  }

  function clearSketch() {
    clearInvalidEdges();
    if (startPoint) overlaySource.removeFeature(startPoint);
    startPoint = undefined;
    drawing = false;
    if (sketchListener) unByKey(sketchListener);
    sketchListener = undefined;
    if (progress) {
      controls?.onSketch(null);
      snap?.setActive(true);
      draw?.setTrace(snapOptions.enabled);
    }
    progress = null;
  }
  let snap: Snap | null = null;
  let snapOptions: SnapOptions = { ...DEFAULT_SNAP };
  let measureSketch: Feature<Geometry> | null = null;
  let traceStart: TraceTarget | null = null;

  const overlaySource = new VectorSource({ wrapX: false });
  const overlayLayer = new VectorLayer({
    source: overlaySource,
    style(feature) {
      const kind = feature.get("kind");
      if (kind === "invalid-edges")
        return new Style({
          stroke: new Stroke({ color: "#df4141", width: 5 }),
          zIndex: 5,
        });
      if (kind === "picked-vertex" || kind === "vertices" || kind === "sketch-start") {
        const picked = kind !== "vertices";
        return new Style({
          image: new CircleStyle({
            radius: picked ? 7 : 4.5,
            fill: new Fill({ color: picked ? "#ffd264" : "#fffefa" }),
            stroke: new Stroke({ color: "#175e65", width: 2 }),
          }),
          zIndex: picked ? 3 : 2,
        });
      }
      if (kind === "snap-indicator") {
        return new Style({
          zIndex: 6,
          text: new Text({
            text: feature.get("target"),
            offsetY: -22,
            font: "600 12px system-ui",
            padding: [3, 6, 3, 6],
            fill: new Fill({ color: "#ffffff" }),
            backgroundFill: new Fill({ color: "#175e65" }),
          }),
          image: new CircleStyle({
            radius: 8,
            stroke: new Stroke({ color: "#18bba8", width: 3 }),
          }),
        });
      }
      return new Style({
        stroke: new Stroke({ color: "#d5ab6c", width: 2, lineDash: [8, 6] }),
        fill: new Fill({ color: "rgba(213, 171, 108, 0.12)" }),
        image: new CircleStyle({
          radius: 4,
          fill: new Fill({ color: "#d5ab6c" }),
          stroke: new Stroke({ color: "#f3d39a", width: 1.5 }),
        }),
      });
    },
    zIndex: 10_000,
  });
  map.addLayer(overlayLayer);

  const featureSelectable = (feature: Feature<Geometry>) => {
    const layerId = String(feature.get("daenaLayerId") ?? "");
    if (layerId === BASE_LAYER_ID) return currentMode === "static";
    return layerIsSelectable(registry.layerById(layerId), { viewMode: currentMode === "static" });
  };

  const clearTracePreview = () => {
    overlaySource.getFeatures().forEach((feature) => {
      if (feature.get("kind") === "trace-preview") overlaySource.removeFeature(feature);
    });
  };

  const paintTracePreview = (coordinates: number[][]) => {
    clearTracePreview();
    if (coordinates.length === 0) return;
    const distinct =
      coordinates.length >= 2 && (coordinates[0][0] !== coordinates[1][0] || coordinates[0][1] !== coordinates[1][1]);
    const preview =
      coordinates.length >= 2 && distinct
        ? new Feature(new LineString(coordinates))
        : new Feature(new Point(coordinates[0]));
    preview.set("kind", "trace-preview");
    overlaySource.addFeature(preview);
  };

  const findTraceTarget = (coordinate: number[]): TraceTarget | null => {
    const pixel = (view.getResolution() ?? 1) * 16;
    const maxDist = pixel * pixel;
    const candidates: Feature<Geometry>[] = [];
    if (registry.indexSize() === 0) {
      registry.forEachVectorFeature((feature) => candidates.push(feature));
    } else {
      for (const record of registry.queryExtent(
        authoredExtentFromView([
          coordinate[0] - pixel,
          coordinate[1] - pixel,
          coordinate[0] + pixel,
          coordinate[1] + pixel,
        ]),
      )) {
        const feature = registry.getFeatureById(record.id);
        if (feature) candidates.push(feature);
      }
    }
    let best: TraceTarget | null = null;
    for (const feature of candidates) {
      const layerId = String(feature.get("daenaLayerId") ?? "");
      if (!layerIsVisible(registry.layerById(layerId))) continue;
      const geometry = feature.getGeometry();
      if (!geometry) continue;
      for (const candidate of olTracePaths(geometry)) {
        if (candidate.path.length < 2) continue;
        const hit = closestHitOnLine(candidate.path, coordinate);
        if (!hit || hit.distanceSq > maxDist) continue;
        if (!best || hit.distanceSq < best.hit.distanceSq) best = { ...candidate, hit };
      }
    }
    return best;
  };

  const sameTracePath = (left: { path: number[][]; closed: boolean }, right: { path: number[][]; closed: boolean }) =>
    left.closed === right.closed &&
    left.path.length === right.path.length &&
    left.path.every((point, index) => point[0] === right.path[index][0] && point[1] === right.path[index][1]);

  const commitTrace = (start: TraceTarget, end: PathHit) => {
    const editable = activeEditableLayer();
    const source = editable ? registry.sourceFor(editable.id) : null;
    if (!editable || !source) return;
    const coordinates = traceSubpath(start.path, start.hit, end, start.closed);
    if (coordinates.length < 2) {
      options.onDiagnostic?.("geometry.trace.invalid", "Trace did not produce a usable path.");
      return;
    }
    const feature = new Feature(new LineString(coordinates));
    feature.setId(crypto.randomUUID());
    feature.setProperties({
      daenaLayerId: editable.id,
      kind: "route",
      name: null,
    });
    source.addFeature(feature);
    queueMicrotask(() => options.onSourceCommitted());
  };

  const authoredExtentFromView = (extent: number[]): SpatialExtent => {
    const corners = [
      viewToAuthored([extent[0], extent[1]], options.coordinateSpace),
      viewToAuthored([extent[2], extent[1]], options.coordinateSpace),
      viewToAuthored([extent[0], extent[3]], options.coordinateSpace),
      viewToAuthored([extent[2], extent[3]], options.coordinateSpace),
    ];
    return [
      Math.min(corners[0][0], corners[1][0], corners[2][0], corners[3][0]),
      Math.min(corners[0][1], corners[1][1], corners[2][1], corners[3][1]),
      Math.max(corners[0][0], corners[1][0], corners[2][0], corners[3][0]),
      Math.max(corners[0][1], corners[1][1], corners[2][1], corners[3][1]),
    ];
  };

  const select = new Select({
    layers: (layer) => registry.isSelectableVectorLayer(layer),
    hitTolerance: 6,
    multi: !controls,
    style: controls ? null : undefined,
    condition: (event) =>
      (!controls || singleClick(event)) &&
      !options.getPickArmed() &&
      (currentMode === "select" || currentMode === "static"),
    filter: featureSelectable,
  });
  const modify = new PointModify({
    features: select.getFeatures(),
    pixelTolerance: 10,
    deleteCondition: (event) => (!controls || singleClick(event)) && altKeyOnly(event),
    filter(feature) {
      const layerId = String(feature.get("daenaLayerId") ?? "");
      return layerAcceptsEdits(registry.layerById(layerId));
    },
  });
  const translate = new Translate({ features: select.getFeatures(), hitTolerance: 6 });
  const dragBox = new DragBox({ condition: platformModifierKeyOnly });

  if (!options.readOnly) {
    map.addInteraction(select);
    map.addInteraction(modify);
    map.addInteraction(translate);
    map.addInteraction(dragBox);
  } else {
    map.addInteraction(select);
    select.setActive(true);
    modify.setActive(false);
    translate.setActive(false);
    dragBox.setActive(options.allowLockedBoxSelection === true);
  }

  const activeEditableLayer = (): VectorLayerDefinition | null => {
    const layer = registry.layerById(activeLayerId ?? "");
    return layerAcceptsEdits(layer) ? layer : null;
  };

  const clearOverlaySketch = () => {
    overlaySource.clear(true);
    measureSketch = null;
  };

  const clearMeasureReadout = () => {
    clearOverlaySketch();
    options.onMeasureReadout?.(null);
  };

  let indicator: Feature<Point> | undefined;
  function clearSnap() {
    if (indicator) overlaySource.removeFeature(indicator);
    indicator = undefined;
  }

  const removeDrawingInteractions = () => {
    clearSnap();
    vertices?.dispose();
    vertices = undefined;
    clearSketch();
    if (draw) map.removeInteraction(draw);
    if (snap) map.removeInteraction(snap);
    draw = null;
    snap = null;
  };

  const attachSnap = () => {
    if (!snapOptions.enabled) return;
    snap = new Snap({
      source: registry.snapSource,
      edge: snapOptions.edge,
      vertex: snapOptions.vertex,
      intersection: snapOptions.intersection,
    });
    snap.on("snap", ({ vertex, feature, segment }) => {
      if (options.getPickArmed() || controls?.isPanning()) return clearSnap();
      const layer = registry.layerById(String(feature.get("daenaLayerId")));
      const name = String(feature.get("name") || layer?.name || "Geography");
      const target = (segment ? "Edge" : "Point") + " · " + (name.length > 28 ? name.slice(0, 27) + "…" : name);
      if (!indicator) {
        indicator = new Feature(new Point(vertex));
        indicator.set("kind", "snap-indicator");
        overlaySource.addFeature(indicator);
      }
      indicator.set("target", target);
      indicator.getGeometry()?.setCoordinates(vertex);
    });
    snap.on("unsnap", clearSnap);
    map.addInteraction(snap);
  };

  const formatDistance = (value: number) => {
    const units = unitsForCoordinateSpace(options.coordinateSpace);
    return formatMeasurement(value, units.length);
  };

  const formatArea = (value: number) => {
    const units = unitsForCoordinateSpace(options.coordinateSpace);
    return formatMeasurement(value, units.area);
  };

  const emitMeasureFromGeometry = (geometry: Geometry) => {
    const type = geometry.getType();
    if (type === "LineString") {
      const line = geometry as import("ol/geom/LineString.js").default;
      const coords = line.getCoordinates().map((coord) => viewToAuthored(coord, options.coordinateSpace));
      const value =
        currentMode === "measure-distance" && coords.length >= 2
          ? pointDistance(coords[0], coords[coords.length - 1], options.coordinateSpace)
          : pathLength(coords, options.coordinateSpace);
      const last = coords[coords.length - 1];
      options.onMeasureReadout?.({
        label: currentMode === "measure-distance" ? formatDistance(value) : formatDistance(value),
        point: last,
      });
      return;
    }
    if (type === "Polygon") {
      const polygon = geometry as Polygon;
      const ring =
        polygon
          .getLinearRing(0)
          ?.getCoordinates()
          .map((coord) => viewToAuthored(coord, options.coordinateSpace)) ?? [];
      const value = polygonArea(ring, options.coordinateSpace);
      const last = ring[ring.length - 1];
      options.onMeasureReadout?.({ label: formatArea(value), point: last });
    }
  };

  const pruneSelection = () => {
    const collection = select.getFeatures();
    const keep = collection.getArray().filter((feature) => featureSelectable(feature as Feature<Geometry>));
    if (keep.length === collection.getLength()) return;
    collection.clear();
    for (const feature of keep) collection.push(feature);
    options.onSelectionChange();
  };

  const configureMode = (mode: VectorDrawMode) => {
    removeDrawingInteractions();
    clearMeasureReadout();
    traceStart = null;
    currentMode = options.readOnly ? "static" : mode;
    pruneSelection();
    if (options.readOnly) {
      select.setActive(true);
      modify.setActive(false);
      translate.setActive(false);
      dragBox.setActive(options.allowLockedBoxSelection === true);
      return;
    }
    const editable = activeEditableLayer();
    const selecting = currentMode === "select";
    const measuring = isMeasureMode(currentMode);
    select.setActive(currentMode === "static" || selecting);
    const editingPoints = currentMode === "edit-points";
    modify.setActive(editingPoints || (selecting && !controls));
    translate.setActive(selecting);
    dragBox.setActive(selecting || (currentMode === "static" && options.allowLockedBoxSelection === true));

    if (editingPoints) {
      const feature = select.getFeatures().item(0);
      if (controls && feature && featureSelectable(feature)) {
        vertices = editVertices(feature, modify, overlaySource, controls.onVertex, options.onSourceCommitted);
      }
      attachSnap();
      return;
    }

    if (measuring) {
      const drawType =
        currentMode === "measure-area" ? "Polygon" : currentMode === "measure-distance" ? "LineString" : "LineString";
      draw = new Draw({
        source: overlaySource,
        type: drawType,
        maxPoints: currentMode === "measure-distance" ? 2 : undefined,
        stopClick: true,
      });
      draw.on("drawstart", (event) => {
        measureSketch = event.feature as Feature<Geometry>;
        overlaySource.clear(true);
      });
      draw.on("drawend", (event) => {
        const geometry = (event.feature as Feature<Geometry>).getGeometry();
        if (geometry) emitMeasureFromGeometry(geometry);
      });
      map.addInteraction(draw);
      attachSnap();
      return;
    }

    if (currentMode === "trace") {
      if (editable && snapOptions.enabled) attachSnap();
      return;
    }

    if (!editable || currentMode === "static" || currentMode === "select") {
      if (selecting && snapOptions.enabled) {
        attachSnap();
        // A selection click and its overlap menu must hit the same pixel.
        if (controls) snap?.setActive(false);
      }
      return;
    }

    if (!isDrawMode(currentMode)) return;

    const drawMode = currentMode;
    const source = registry.sourceFor(editable.id);
    if (!source) return;
    draw = new Draw({
      source,
      condition: (event) => !controls?.isPanning() && noModifierKeys(event),
      finishCondition: () => drawMode === "rectangle" || !progress || progress.canFinish,
      type:
        drawMode === "point"
          ? "Point"
          : drawMode === "linestring"
            ? "LineString"
            : drawMode === "rectangle"
              ? "Circle"
              : "Polygon",
      geometryFunction: drawMode === "rectangle" ? createBox() : undefined,
      freehand: drawMode === "freehand",
      trace: drawMode !== "freehand" && (!controls || snapOptions.enabled),
      traceSource: registry.snapSource,
      stopClick: true,
    });
    draw.on("drawstart", ({ feature }) => {
      drawing = true;
      if (!controls || drawMode === "point" || drawMode === "freehand") return;
      const geometry = feature.getGeometry();
      if (!(geometry instanceof SimpleGeometry)) return;
      if (drawMode === "polygon") {
        startPoint = new Feature(new Point(geometry.getFirstCoordinate()));
        startPoint.set("kind", "sketch-start");
        overlaySource.addFeature(startPoint);
      }
      const update = () => {
        // OpenLayers includes the moving pointer and, for polygons, a closing point.
        const flat = geometry.getFlatCoordinates();
        const stride = geometry.getStride();
        const required = drawMode === "polygon" ? 3 : 2;
        const transientPoints = drawMode === "polygon" ? 2 : 1;
        const points = drawMode === "rectangle" ? 1 : Math.max(1, flat.length / stride - transientPoints);
        if (progress?.points === points) return;
        const distinct = new Set<string>();
        for (let i = 0; i < points * stride && distinct.size < required; i += stride) {
          distinct.add(flat[i] + "," + flat[i + 1]);
        }
        clearInvalidEdges();
        const closed = drawMode === "polygon";
        const path = [];
        for (let i = 0; i < points * stride; i += stride) path.push([flat[i], flat[i + 1]]);
        if (closed) path.push(path[0]);
        const issue = points >= required ? checkPaths([path], closed) : null;
        if (issue) {
          invalidEdges = new Feature(new MultiLineString(issue.segments));
          invalidEdges.set("kind", "invalid-edges");
          overlaySource.addFeature(invalidEdges);
        }
        progress = { points, canFinish: distinct.size === required && !issue, issue: issue?.message };
        controls.onSketch(progress);
      };
      sketchListener = geometry.on("change", update);
      update();
    });
    draw.on("drawabort", clearSketch);
    draw.on("drawend", (event) => {
      clearSketch();
      const feature = event.feature as Feature<Geometry>;
      feature.setId(crypto.randomUUID());
      feature.setProperties({
        daenaLayerId: editable.id,
        kind: kindForDrawMode(drawMode),
        name: null,
      });
      if (drawMode === "freehand") {
        const converted = codec.toVectorFeature(feature, editable.id);
        if (!converted) {
          queueMicrotask(() => source.removeFeature(feature));
          options.onDiagnostic?.("vector.geometry.invalid", "Freehand geometry could not be represented.");
          return;
        }
        const simplified = simplifyFreehandGeometry(converted.geometry, view.getZoom() ?? 0);
        if ("error" in simplified) {
          queueMicrotask(() => source.removeFeature(feature));
          options.onDiagnostic?.(simplified.error, "Freehand geometry exceeded the editor budget or was invalid.");
          return;
        }
        feature.setGeometry(codec.readGeometry(simplified));
      }
      queueMicrotask(() => {
        options.onSourceCommitted();
        controls?.onDrawn(String(feature.getId()));
      });
    });
    map.addInteraction(draw);
    attachSnap();
  };

  select.on("select", () => options.onSelectionChange());
  dragBox.on("boxend", () => {
    if (currentMode !== "select" && !(currentMode === "static" && options.allowLockedBoxSelection === true)) return;
    const extent = dragBox.getGeometry().getExtent();
    select.getFeatures().clear();
    const consider = (feature: Feature<Geometry>) => {
      if (!featureSelectable(feature)) return;
      const geometry = feature.getGeometry();
      if (!geometry || !geometry.intersectsExtent(extent)) return;
      select.getFeatures().push(feature);
    };
    if (registry.indexSize() === 0) {
      registry.forEachVectorFeature(consider);
    } else {
      for (const record of registry.queryExtent(authoredExtentFromView(extent))) {
        const feature = registry.getFeatureById(record.id);
        if (feature) consider(feature);
      }
    }
    options.onSelectionChange();
  });
  if (!controls) modify.on("modifyend", () => options.onSourceCommitted());
  if (controls) translate.on("translatestart", () => snap?.setActive(true));
  translate.on("translateend", () => {
    if (controls) {
      snap?.setActive(false);
      clearSnap();
    }
    options.onSourceCommitted();
  });

  map.on("pointermove", (event) => {
    if (event.dragging || options.getPickArmed()) return;
    if (currentMode === "trace") {
      const hover = findTraceTarget(event.coordinate);
      if (traceStart && hover && sameTracePath(traceStart, hover)) {
        paintTracePreview(traceSubpath(traceStart.path, traceStart.hit, hover.hit, traceStart.closed));
      } else if (traceStart) {
        paintTracePreview([traceStart.hit.point]);
      } else {
        clearTracePreview();
      }
    }
  });
  map.on("singleclick", (event) => {
    if (controls && !options.getPickArmed()) {
      if (vertices && !event.originalEvent?.altKey) {
        vertices.pick(event.coordinate, (view.getResolution() ?? 1) * 10);
      }
      if (currentMode === "select" || currentMode === "static") {
        const ids = new Set<string>();
        map.forEachFeatureAtPixel(
          event.pixel,
          (feature) => {
            if (feature instanceof Feature && featureSelectable(feature) && feature.getId() !== undefined)
              ids.add(String(feature.getId()));
          },
          { hitTolerance: 6, layerFilter: registry.isSelectableVectorLayer },
        );
        controls.onOverlaps(ids.size > 1 ? [...ids] : []);
      }
    }
    if (currentMode !== "trace" || options.getPickArmed() || options.readOnly) return;
    const target = findTraceTarget(event.coordinate);
    if (!target) {
      traceStart = null;
      clearTracePreview();
      return;
    }
    event.stopPropagation();
    if (!traceStart || !sameTracePath(traceStart, target)) {
      traceStart = target;
      paintTracePreview([target.hit.point]);
      return;
    }
    commitTrace(traceStart, target.hit);
    traceStart = null;
    clearTracePreview();
  });

  configureMode(currentMode);

  return {
    select,
    configureMode,
    setActiveLayerId(layerId) {
      activeLayerId = layerId;
    },
    setSnapOptions(next) {
      snapOptions = { ...next };
      configureMode(currentMode);
    },
    clearMeasure: clearMeasureReadout,
    clearSelection() {
      select.getFeatures().clear();
      options.onSelectionChange();
    },
    dispose() {
      removeDrawingInteractions();
      select.getFeatures().clear();
      overlaySource.clear(true);
      map.removeLayer(overlayLayer);
    },
    currentMode: () => currentMode,
    hasSketch: () => drawing || traceStart !== null,
    finishSketch: () => {
      if (progress?.canFinish) draw?.finishDrawing();
    },
    clearSnap,
    pauseSketchSnap(paused) {
      if (!progress || !snap) return;
      clearSnap();
      snap.setActive(!paused);
      draw?.setTrace(!paused);
    },
    removeVertex: () => vertices?.remove(),
    cancelVertexDrag: () => vertices?.cancel() ?? false,
    undoPoint: () => {
      if (progress) draw?.removeLastPoint();
    },
    cancelSketch: () => draw?.abortDrawing(),
  };
}
