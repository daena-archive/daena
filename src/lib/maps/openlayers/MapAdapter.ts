import Map from "ol/Map.js";
import Feature from "ol/Feature.js";
import { fromExtent } from "ol/geom/Polygon.js";
import Point from "ol/geom/Point.js";
import CircleStyle from "ol/style/Circle.js";
import View from "ol/View.js";
import VectorLayer from "ol/layer/Vector.js";
import VectorSource from "ol/source/Vector.js";
import Fill from "ol/style/Fill.js";
import Stroke from "ol/style/Stroke.js";
import Style from "ol/style/Style.js";
import { createEmpty, extend, getCenter } from "ol/extent.js";
import { defaults as defaultInteractions } from "ol/interaction/defaults.js";
import "ol/ol.css";
import type { MapAnchor, MapCoordinateSpace } from "../../../../packages/plugin-sdk/src/maps";
import { authoredToView, viewToAuthored } from "../editor/coordinate-space";
import {
  BASE_LAYER_ID,
  type MapLayerDefinition,
  type VectorDrawMode,
  type VectorFeature,
  type VectorFeatureCollection,
} from "../native-vector/types";
import { createBackgroundRegistry, type RuntimeBackground } from "./background-registry";
import { collectionSignature, createFeatureCodec } from "./feature-codec";
import { anchorForFeature, featureAtPixel } from "./hit-testing";
import {
  createInteractionManager,
  type DrawingControls,
  type MeasureReadout,
  type SnapOptions,
} from "./interaction-manager";
import { createLayerRegistry, type RasterLayerSource } from "./layer-registry";
import { HOVER_PREVIEW_ID } from "../physical/landmass-selection";
import { bindMapLifecycle } from "./lifecycle";
import {
  maxZoomForCoordinateSpace,
  projectionFromCoordinateSpace,
  resolutionsForCoordinateSpace,
  viewExtentForCoordinateSpace,
} from "./projection";

export const RENDERER_UNAVAILABLE = "vector.renderer.unavailable";

const liveAdapters = new Set<MapAdapter>();

export function liveMapAdapterCount() {
  return liveAdapters.size;
}

/** @deprecated use liveMapAdapterCount */
export function liveNativeVectorEditorCount() {
  return liveMapAdapterCount();
}

export type MapAdapterView = { center: [number, number]; zoom: number; rotation: number };

export type MapAdapterCommandPayload =
  | { type: "replace-collection"; collection: VectorFeatureCollection; label?: string; coalesceKey?: string }
  | { type: "selection-ids"; ids: string[] }
  | { type: "set-view"; center: [number, number]; zoom: number; rotation: number };

export type MapAdapter = {
  setMode: (mode: VectorDrawMode) => void;
  switchLayer: (layerId: string) => void;
  syncDocument: (
    collection: VectorFeatureCollection,
    layers: readonly MapLayerDefinition[],
    rasters?: ReadonlyMap<string, RasterLayerSource>,
  ) => void;
  syncLayers: (layers: readonly MapLayerDefinition[], rasters?: ReadonlyMap<string, RasterLayerSource>) => void;
  syncBackgrounds: (backgrounds: readonly RuntimeBackground[]) => void;
  setBackground: (background: RuntimeBackground | null) => void;
  setBackgroundVisible: (visible: boolean) => void;
  applyView: (center: [number, number], zoom: number, rotation?: number) => void;
  setZoom: (zoom: number) => void;
  currentView: () => MapAdapterView;
  hasSketch: () => boolean;
  finishSketch: () => void;
  undoPoint: () => void;
  removeVertex: () => void;
  cancelVertexDrag: () => boolean;
  pauseSketchSnap: (paused: boolean) => void;
  cancelSketch: () => void;
  markPoint: (point: [number, number] | null) => void;
  panBy: (dx: number, dy: number) => void;
  panCardinal: (x: number, y: number) => void;
  resetView: () => void;
  fitExtent: () => void;
  fitMapBounds: () => void;
  fitSelection: (ids?: readonly string[]) => void;
  actualPixels: () => void;
  focusFeature: (featureId: string) => boolean;
  focusPoint: (authored: [number, number], zoom?: number) => void;
  clearSelection: () => void;
  flush: () => void;
  selectedFeatureIds: () => string[];
  selectedFeature: () => VectorFeature | null;
  resize: () => void;
  setGeometryPreview: (features: VectorFeature[] | null) => void;
  setSnapOptions: (options: SnapOptions) => void;
  setSnapTargetLayerIds: (ids: ReadonlySet<string>) => void;
  clearMeasure: () => void;
  selectFeatureIds: (ids: readonly string[]) => void;
  dispose: () => void;
};

export function createMapAdapter(
  container: HTMLElement,
  session: {
    draft: VectorFeatureCollection;
    layers: readonly MapLayerDefinition[];
    activeLayerId: string | null;
    coordinateSpace: MapCoordinateSpace;
    setActiveLayerId: (id: string) => void;
    onCommand?: (payload: MapAdapterCommandPayload) => void;
    onDiagnostic?: (code: string, detail: string) => void;
    onSelect?: (feature: VectorFeature | null) => void;
    onSelectionChange?: (ids: string[]) => void;
    onDoubleClick?: (featureId: string) => void;
    drawingControls?: DrawingControls;
    pickArmed?: boolean;
    onMapPick?: (anchor: MapAnchor) => void;
    onCoordinateClick?: (authored: [number, number], modifiers: { shiftKey: boolean; altKey: boolean }) => boolean;
    onCoordinateHover?: (authored: [number, number] | null) => void;
    backgrounds?: readonly RuntimeBackground[];
    background?: RuntimeBackground | null;
    rasters?: ReadonlyMap<string, RasterLayerSource>;
    showMapBounds?: boolean;
    initialView?: MapAdapterView | null;
    onViewChange?: (view: MapAdapterView) => void;
    readOnly?: boolean;
    onMeasureReadout?: (readout: MeasureReadout | null) => void;
    initialSnapOptions?: SnapOptions;
    labelsVisible?: boolean | ((layerId: string) => boolean);
    allowLockedBoxSelection?: boolean;
  },
): MapAdapter | { error: typeof RENDERER_UNAVAILABLE; detail: string } {
  let disposed = false;
  let applyingView = false;
  let ignoreNextMoveEnd = true;
  let activeLayerId = session.activeLayerId;
  const readOnly = session.readOnly === true;
  const space = session.coordinateSpace;
  const projection = projectionFromCoordinateSpace(space);
  const codec = createFeatureCodec(space, projection);
  const extent = viewExtentForCoordinateSpace(space);
  const maxZoom = maxZoomForCoordinateSpace(space);

  const registry = createLayerRegistry(session.draft, session.layers, codec, space, projection, {
    showAuthorColors: Boolean(session.drawingControls),
    labelsVisible: session.labelsVisible,
  });
  const previewSource = new VectorSource({ wrapX: false });
  const previewStyle = new Style({
    fill: new Fill({ color: "rgba(213, 171, 108, 0.22)" }),
    stroke: new Stroke({ color: "#d5ab6c", width: 2, lineDash: [10, 8] }),
  });
  const hoverPreviewStyle = new Style({
    fill: new Fill({ color: "rgba(213, 171, 108, 0.12)" }),
    stroke: new Stroke({ color: "#d5ab6c", width: 1.5, lineDash: [4, 4] }),
  });
  const previewLayer = new VectorLayer({
    source: previewSource,
    style: (feature) => (String(feature.getId() ?? "") === HOVER_PREVIEW_ID ? hoverPreviewStyle : previewStyle),
    zIndex: 9_000,
  });
  const backgrounds = createBackgroundRegistry((detail) => {
    session.onDiagnostic?.(RENDERER_UNAVAILABLE, detail);
  });

  const initialCenter = session.initialView?.center ?? [(extent[0] + extent[2]) / 2, (extent[1] + extent[3]) / 2];
  const view = new View({
    projection,
    center: authoredToView(initialCenter, space),
    zoom: session.initialView?.zoom ?? 1,
    rotation: session.initialView?.rotation ?? 0,
    minZoom: 0,
    maxZoom,
    resolutions: resolutionsForCoordinateSpace(space, maxZoom + 1),
    extent,
    showFullExtent: true,
    constrainOnlyCenter: true,
  });

  // A blank frame has no image or base geometry to show its editable area.
  const bounds = session.showMapBounds
    ? [
        new VectorLayer({
          source: new VectorSource({ features: [new Feature(fromExtent(extent))], wrapX: false }),
          style: new Style({
            stroke: new Stroke({ color: "#597f79", width: 1.5, lineDash: [6, 4] }),
            fill: new Fill({ color: "rgba(94,148,134,0.08)" }),
          }),
        }),
      ]
    : [];
  let map: Map;
  try {
    map = new Map({
      target: container,
      layers: [...bounds, backgrounds.group, registry.group, previewLayer],
      view,
      controls: [],
      interactions: defaultInteractions({ altShiftDragRotate: false, pinchRotate: false }),
    });
  } catch (cause) {
    return {
      error: RENDERER_UNAVAILABLE,
      detail: cause instanceof Error ? cause.message : "OpenLayers failed to create the map view.",
    };
  }

  const lifecycle = bindMapLifecycle(map, container);

  const emitSelection = () => {
    registry.selectedIds.clear();
    for (const feature of interactions.select.getFeatures().getArray()) {
      registry.selectedIds.add(String(feature.getId() ?? ""));
    }
    registry.refreshStyle();
    const ids = [...registry.selectedIds];
    session.onSelectionChange?.(ids);
    const selected = interactions.select.getFeatures().item(0);
    session.onSelect?.(selected ? codec.toVectorFeature(selected, activeLayerId ?? BASE_LAYER_ID) : null);
  };

  const commitSource = (label?: string, coalesceKey?: string) => {
    const collection = registry.collectionFromLayers();
    const nextSignature = collectionSignature(collection);
    if (nextSignature === registry.lastSignature) return;
    registry.lastSignature = nextSignature;
    registry.syncIndex(collection);
    registry.syncSnap(collection);
    session.onCommand?.({ type: "replace-collection", collection, label, coalesceKey });
  };

  const interactions = createInteractionManager({
    map,
    view,
    registry,
    codec,
    coordinateSpace: space,
    getActiveLayerId: () => activeLayerId,
    getPickArmed: () => Boolean(session.pickArmed),
    readOnly,
    onSourceCommitted: () => commitSource("Edit geometry"),
    drawingControls: session.drawingControls,
    onSelectionChange: emitSelection,
    onDiagnostic: session.onDiagnostic,
    onMeasureReadout: session.onMeasureReadout,
    allowLockedBoxSelection: session.allowLockedBoxSelection === true,
  });

  if (session.initialSnapOptions) {
    interactions.setSnapOptions(session.initialSnapOptions);
  }

  const currentBackgrounds = (): readonly RuntimeBackground[] => {
    if (session.backgrounds) return session.backgrounds;
    return session.background ? [session.background] : [];
  };

  const releaseViewGuard = () => {
    requestAnimationFrame(() => {
      applyingView = false;
    });
  };

  const fitContent = () => {
    applyingView = true;
    if (session.initialView && currentBackgrounds().length === 0 && session.draft.features.length === 0) {
      view.setCenter(authoredToView(session.initialView.center, space));
      view.setZoom(session.initialView.zoom);
      view.setRotation(session.initialView.rotation ?? 0);
      releaseViewGuard();
      return;
    }
    const rasters = currentBackgrounds();
    if (rasters.length > 0) {
      const xs = rasters.flatMap((item) => [item.extent[0], item.extent[2]]);
      const ys = rasters.flatMap((item) => [item.extent[1], item.extent[3]]);
      const authored: [number, number, number, number] = [
        Math.min(...xs),
        Math.min(...ys),
        Math.max(...xs),
        Math.max(...ys),
      ];
      const viewExtent = [
        ...authoredToView([authored[0], authored[1]], space),
        ...authoredToView([authored[2], authored[3]], space),
      ];
      const fitted: [number, number, number, number] = [
        Math.min(viewExtent[0], viewExtent[2]),
        Math.min(viewExtent[1], viewExtent[3]),
        Math.max(viewExtent[0], viewExtent[2]),
        Math.max(viewExtent[1], viewExtent[3]),
      ];
      view.fit(fitted, { padding: [28, 28, 28, 28], maxZoom, duration: 0 });
      releaseViewGuard();
      return;
    }
    const bounds = codec.collectionBounds(session.draft);
    if (bounds) view.fit(bounds, { padding: [28, 28, 28, 28], maxZoom: Math.min(8, maxZoom), duration: 0 });
    else {
      view.setCenter(authoredToView(initialCenter, space));
      view.setZoom(session.initialView?.zoom ?? 1);
    }
    releaseViewGuard();
  };

  map.on("pointermove", (event) => {
    if (disposed) return;
    if (event.dragging || session.pickArmed) {
      session.onCoordinateHover?.(null);
      return;
    }
    const next = featureAtPixel(map, registry, event.pixel);
    const id = next ? String(next.getId() ?? "") : null;
    if (id !== registry.hoveredId) registry.setHovered(id);
    session.onCoordinateHover?.(viewToAuthored(event.coordinate as [number, number], space));
  });
  const viewport = map.getViewport();
  const onPointerLeave = () => {
    interactions.clearSnap();
    session.onCoordinateHover?.(null);
  };
  viewport.addEventListener("pointerleave", onPointerLeave);
  map.on("singleclick", (event) => {
    if (session.pickArmed) {
      session.onMapPick?.(
        anchorForFeature(
          featureAtPixel(map, registry, event.pixel),
          event.coordinate,
          activeLayerId ?? BASE_LAYER_ID,
          space,
          codec,
        ),
      );
      return;
    }
    const origin = event.originalEvent;
    session.onCoordinateClick?.(viewToAuthored(event.coordinate as [number, number], space), {
      shiftKey: Boolean(origin && "shiftKey" in origin && origin.shiftKey),
      altKey: Boolean(origin && "altKey" in origin && origin.altKey),
    });
  });
  map.on("dblclick", (event) => {
    if (session.pickArmed) return;
    if (interactions.currentMode() === "select" && session.drawingControls) {
      const id = featureAtPixel(map, registry, event.pixel)?.getId();
      if (id !== undefined && registry.selectedIds.has(String(id))) {
        event.preventDefault();
        session.drawingControls.onEditPoints(String(id));
        return false;
      }
    }
    if (interactions.currentMode() !== "static") return;
    const feature = featureAtPixel(map, registry, event.pixel);
    if (feature?.getId() !== undefined) session.onDoubleClick?.(String(feature.getId()));
  });
  const currentView = (): MapAdapterView => ({
    center: viewToAuthored(view.getCenter() ?? authoredToView(initialCenter, space), space),
    zoom: view.getZoom() ?? 0,
    rotation: view.getRotation() ?? 0,
  });
  map.on("moveend", () => {
    if (applyingView || ignoreNextMoveEnd || !view.getCenter()) return;
    const next = currentView();
    session.onViewChange?.(next);
    session.onCommand?.({ type: "set-view", ...next });
  });

  backgrounds.sync(currentBackgrounds(), space, projection);
  registry.sync(session.layers, session.draft, session.rasters);
  applyingView = true;
  if (!session.initialView) fitContent();
  else releaseViewGuard();
  requestAnimationFrame(() => {
    requestAnimationFrame(() => {
      ignoreNextMoveEnd = false;
    });
  });

  const fitSelection = (ids?: readonly string[]) => {
    const wanted = ids && ids.length > 0 ? new Set(ids) : registry.selectedIds;
    const extentToFit = createEmpty();
    let found = false;
    registry.forEachVectorFeature((feature) => {
      const id = String(feature.getId() ?? "");
      if (wanted.size > 0 && !wanted.has(id)) return;
      const geometry = feature.getGeometry();
      if (!geometry) return;
      extend(extentToFit, geometry.getExtent());
      found = true;
    });
    if (!found) {
      fitContent();
      return;
    }
    applyingView = true;
    if (extentToFit[0] === extentToFit[2] && extentToFit[1] === extentToFit[3]) {
      view.setCenter(getCenter(extentToFit));
      view.setZoom(Math.min(6, maxZoom));
    } else view.fit(extentToFit, { padding: [48, 48, 48, 48], maxZoom: Math.min(8, maxZoom), duration: 0 });
    releaseViewGuard();
  };

  let adapter: MapAdapter;
  adapter = {
    setMode: interactions.configureMode,
    switchLayer(layerId) {
      activeLayerId = layerId;
      interactions.setActiveLayerId(layerId);
      session.setActiveLayerId(layerId);
      interactions.configureMode(interactions.currentMode() === "static" ? "static" : "select");
    },
    syncDocument(collection, layers, rasters) {
      const previousIds = [...registry.selectedIds];
      registry.sync(layers, collection, rasters ?? session.rasters);
      interactions.select.getFeatures().clear();
      for (const id of previousIds) {
        const feature = registry.getFeatureById(id);
        if (feature) interactions.select.getFeatures().push(feature);
      }
      emitSelection();
      interactions.configureMode(interactions.currentMode());
    },
    syncLayers(layers, rasters) {
      registry.sync(layers, registry.collectionFromLayers(), rasters ?? session.rasters);
      interactions.configureMode(interactions.currentMode());
    },
    syncBackgrounds(next) {
      backgrounds.sync(next, space, projection);
    },
    setBackground(background) {
      backgrounds.sync(background ? [background] : [], space, projection);
    },
    setBackgroundVisible(visible) {
      backgrounds.group.setVisible(visible);
    },
    applyView(center, zoom, rotation = 0) {
      applyingView = true;
      view.setCenter(authoredToView(center, space));
      view.setZoom(zoom);
      view.setRotation(rotation);
      releaseViewGuard();
    },
    setZoom: (zoom) => view.setZoom(zoom),
    currentView,
    hasSketch: interactions.hasSketch,
    finishSketch: interactions.finishSketch,
    undoPoint: interactions.undoPoint,
    removeVertex: interactions.removeVertex,
    cancelVertexDrag: interactions.cancelVertexDrag,
    pauseSketchSnap: interactions.pauseSketchSnap,
    cancelSketch: interactions.cancelSketch,
    markPoint(point) {
      previewSource.clear(true);
      if (!point) return;
      const marker = new Feature(new Point(authoredToView(point, space)));
      marker.setStyle([
        new Style({ image: new CircleStyle({ radius: 7, stroke: new Stroke({ color: "#142333", width: 5 }) }) }),
        new Style({ image: new CircleStyle({ radius: 7, stroke: new Stroke({ color: "#fff7df", width: 2 }) }) }),
      ]);
      previewSource.addFeature(marker);
    },
    panBy(dx, dy) {
      const center =
        view.getCenter() ?? authoredToView([(extent[0] + extent[2]) / 2, (extent[1] + extent[3]) / 2], space);
      const next = [center[0] + dx, center[1] + dy] as [number, number];
      view.setCenter(next);
    },
    panCardinal(x, y) {
      const [minX, minY, maxX, maxY] = extent;
      adapter.panBy(((maxX - minX) / 8) * x, ((maxY - minY) / 8) * y);
    },
    resetView: fitContent,
    fitExtent: fitContent,
    fitMapBounds() {
      const size = map.getSize();
      if (!size || size.some((n) => n <= 0)) return;
      const inset = Math.min(12, Math.min(...size) / 8);
      view.fit(extent, { size, padding: [inset, inset, inset, inset], maxZoom });
    },
    fitSelection,
    actualPixels() {
      applyingView = true;
      view.setResolution(1);
      releaseViewGuard();
    },
    focusFeature(featureId) {
      const feature = registry.getFeatureById(featureId);
      const geometry = feature?.getGeometry();
      if (!feature || !geometry) return false;
      const featureExtent = geometry.getExtent();
      if (featureExtent[0] === featureExtent[2] && featureExtent[1] === featureExtent[3]) {
        view.setCenter(getCenter(featureExtent));
        view.setZoom(Math.min(6, maxZoom));
      } else view.fit(featureExtent, { padding: [48, 48, 48, 48], maxZoom: Math.min(8, maxZoom), duration: 0 });
      interactions.select.getFeatures().clear();
      interactions.select.getFeatures().push(feature);
      emitSelection();
      return true;
    },
    focusPoint(authored, zoom = 4) {
      view.setCenter(authoredToView(authored, space));
      view.setZoom(Math.max(2, zoom));
    },
    clearSelection() {
      interactions.clearSelection();
    },
    flush() {
      commitSource();
    },
    selectedFeatureIds() {
      return [...registry.selectedIds];
    },
    selectedFeature() {
      const selected = interactions.select.getFeatures().item(0);
      return selected ? codec.toVectorFeature(selected, activeLayerId ?? BASE_LAYER_ID) : null;
    },
    setGeometryPreview(features) {
      previewSource.clear(true);
      if (!features || features.length === 0) return;
      previewSource.addFeatures(codec.readOlFeatures({ type: "FeatureCollection", features }));
    },
    setSnapOptions: interactions.setSnapOptions,
    setSnapTargetLayerIds(ids) {
      registry.setSnapTargetLayerIds(ids);
    },
    clearMeasure: interactions.clearMeasure,
    selectFeatureIds(ids) {
      interactions.select.getFeatures().clear();
      for (const id of ids) {
        const feature = registry.getFeatureById(id);
        if (feature) interactions.select.getFeatures().push(feature);
      }
      emitSelection();
    },
    resize: () => lifecycle.resize(),
    dispose() {
      if (disposed) return;
      disposed = true;
      viewport.removeEventListener("pointerleave", onPointerLeave);
      previewSource.clear(true);
      interactions.dispose();
      registry.dispose();
      backgrounds.dispose();
      lifecycle.dispose();
      liveAdapters.delete(adapter);
    },
  };

  liveAdapters.add(adapter);
  return adapter;
}

/** Compatibility alias while callers migrate. */
export const createNativeVectorEditor = createMapAdapter;
export type NativeVectorEditor = MapAdapter;
export type NativeVectorBackground = RuntimeBackground;
export type NativeVectorView = MapAdapterView;
