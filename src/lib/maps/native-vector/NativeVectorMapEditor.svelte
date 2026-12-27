<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { displayLanguage } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import { confirmDialog, dialogState } from "$lib/dialogs.svelte";
import { onMount, tick, untrack, type Component, type Snippet } from "svelte";
import { listen } from "@tauri-apps/api/event";
import {
  ChevronDown,
  ChevronUp,
  ChevronRight,
  CircleHelp,
  Copy,
  CopyPlus,
  Download,
  Ellipsis,
  Eye,
  EyeOff,
  GripVertical,
  Hexagon,
  Image as ImageIcon,
  Layers,
  Link2,
  LoaderCircle,
  Lock,
  LockOpen,
  Map as MapIcon,
  Maximize2,
  Minimize2,
  Mountain,
  Pencil,
  RefreshCw,
  RotateCcw,
  Save,
  Scan,
  Minus,
  Plus,
  PanelsTopLeft,
  Scissors,
  Search,
  Settings2,
  SlidersHorizontal,
  SquarePlus,
  Trash2,
} from "@lucide/svelte";
import WorkspaceTopbar from "$lib/layout/WorkspaceTopbar.svelte";
import {
  project,
  PHYSICAL_HISTORICAL_PROGRESS_EVENT,
  type Asset,
  type Entity,
  type FieldValue,
  type PhysicalHistoricalProgress,
  type PhysicalClimateProducts,
  type PhysicalHazardProducts,
  type PhysicalHistoricalProducts,
  type PhysicalHydrologyProducts,
  type PhysicalNaturalEventKind,
  type AtlasRenderRequest,
} from "$lib/project/client";
import {
  IMAGE_MAX_RASTER_LAYERS,
  VECTOR_MAX_FEATURES,
  VECTOR_MAX_LAYERS,
  type MapAnchor,
  type MapBackgroundRef,
  type MapCoordinateSpace,
  type MapLabelV2,
  type MapStyleV2,
} from "../../../../packages/plugin-sdk/src/maps";
import { imageBytes, referencedImages, type ImportPlan, type CanvasImage } from "../canvas/imports";
import NativeVectorImporter from "./NativeVectorImporter.svelte";
import LayerShapes from "./LayerShapes.svelte";
import type { VertexState } from "../openlayers/point-editor";
import type { SketchProgress } from "../openlayers/interaction-manager";
import MapEditorTools from "./MapEditorTools.svelte";
import MapGeometryOps from "./MapGeometryOps.svelte";
import {
  previewPins,
  editLocations,
  locationCommand,
  type LocationEdit,
  type ChangeLocation,
} from "../editor/location-commands";
import MapLocationLinkPanel from "./MapLocationLinkPanel.svelte";
import { createMapAdapter, liveMapAdapterCount, RENDERER_UNAVAILABLE, type MapAdapter } from "../openlayers/MapAdapter";
import type { RuntimeBackground } from "../openlayers/background-registry";
import type { RasterLayerSource } from "../openlayers/layer-registry";
import { maxZoomForCoordinateSpace } from "../openlayers/projection";
import type { NativeVectorSession } from "./session";
import {
  collectionBytes,
  dropRetiredPhysicalLayers,
  featureCountForLayer,
  parseVectorCollection,
  parseVectorLayers,
  sha256Hex,
} from "./source";
import {
  initialVectorEditorState,
  parseVectorDiagnostic,
  reduceVectorEditor,
  type VectorEditorState,
} from "./editor-state";
import {
  VECTOR_PROVIDER,
  BASE_LAYER_ID,
  DEFAULT_VECTOR_LAYER_STYLE,
  featureLayerId,
  layerAcceptsEdits,
  featureName,
  featureSemanticType,
  isRasterLayer,
  isVectorLayer,
  type MapLayerDefinition,
  type VectorDrawMode,
  type VectorFeature,
  type VectorFeatureCollection,
  type VectorLayerDefinition,
} from "./types";
import {
  cloneCollection,
  defaultFeatureLabel,
  featureVertexCount,
  offsetGeometry,
  selectedMetadataSnapshot,
} from "./feature-utils";
import { formatEpoch } from "./epoch-utils";
import EpochControl from "./EpochControl.svelte";
import { wrapGeographicGeometry, wrapLongitude } from "../editor/coordinate-space";
import { paintPhysicalSurface, type PhysicalRasterPaintOptions } from "../physical/raster";
import type { ExportSelection } from "../atlas/layer-selection.ts";
import AtlasRenderPanel from "../atlas/AtlasRenderPanel.svelte";
import type { StudioApi, StudioView, MapPoint } from "../atlas/studio-navigation";
import AtlasStudioView from "../atlas/AtlasStudioView.svelte";
import {
  isOverlayLayer,
  layerBookGroups,
  overlayFamilyFromName,
  overlayFamilyLabel,
  overlayFamilyStyle,
  overlayNameSuggestions,
  reorderLayerBookIds,
  uniqueOverlayLayerName,
  type AtlasOverlayAuthoring,
} from "../atlas/overlay-family.ts";
import LandmassSelectionBar from "../physical/LandmassSelectionBar.svelte";
import {
  combineModeFromModifiers,
  combineSelection,
  displayLandmassGeometry,
  featureFromSelection,
  hoverCoversPoint,
  hoverIsRedundant,
  hoverPreviewFeature,
  invertSelection,
  LANDMASS_HOVER_DELAY_MS,
  occupiedGeometries,
  previewFeature,
  selectionFromProposal,
  selectionMinusOccupied,
  withGeometry,
  type LandmassSelection,
} from "../physical/landmass-selection.ts";
import type { AtlasRegionProposal } from "$lib/project/types";
import DetachPhysicalLayerDialog from "../physical/DetachPhysicalLayerDialog.svelte";
import {
  buildPhysicalDetachPlan,
  isPhysicalDerivedLayerId,
  physicalFeaturesForLayer,
  selectedPhysicalFeatures,
  type PhysicalDetachScope,
} from "../physical/detach";
import MapViewControls from "./MapViewControls.svelte";
import {
  CommandStack,
  PHYSICAL_COORDINATE_SPACE,
  addBackgroundCommand,
  authoredToNormalized,
  backgroundsFromDescriptor,
  buildCreateLayer,
  buildCreateOverlayLayer,
  buildCreateRasterLayer,
  createFeatureCommand,
  buildDuplicateLayer,
  buildRecoveryPackage,
  calibrateImageToWorld,
  calibrateWorldUnits,
  captureDeleteFeatures,
  captureReplaceCollection,
  coordinateSpaceFromDescriptor,
  coordinateSpaceKey,
  createMapDocument,
  defaultViewFromDescriptor,
  deleteLayerCommand,
  duplicateFeaturesCommand,
  duplicateLayerCommand,
  duplicateOffset,
  encodeLayersField,
  extentOfGeometry,
  extentOf,
  listedBackgrounds,
  measurementSummary,
  moveFeaturesToLayerCommand,
  nextBackgroundOrder,
  normalizedToAuthored,
  recoveryPackageBytes,
  removeBackgroundCommand,
  renameLayerCommand,
  reorderBackgroundCommand,
  reorderLayerCommand,
  reorderLayersByIdsCommand,
  replaceBackgroundCommand,
  setBackgroundOpacityCommand,
  setBackgroundVisibilityCommand,
  setDefaultViewCommand,
  setFeatureMetadataCommand,
  setFeaturesMetadataByIdCommand,
  setLayerLockedCommand,
  setLayerOpacityCommand,
  setLayerStyleCommand,
  setLayerVisibilityCommand,
  detachPhysicalFeaturesCommand,
  applyGeometryOperationCommand,
  setSnapSettingsCommand,
  snapEnabledFromDescriptor,
  commitSelectionIds,
  operationLabel,
  type GeometryOpProgress,
  copyFeaturesForPaste,
  decodeFeatureClipboard,
  encodeFeatureClipboard,
  formatMeasurement,
  measureFeature,
  unitsForCoordinateSpace,
  buildMapSearchIndex,
  searchMapFeatures,
  selectableFeatureIds,
  type GeometryPreview,
  type GeometryOperationKind,
  type MapCommand,
} from "../editor";

let {
  focused = true,
  frame,
  suspended = false,
  session,
  mapId,
  mapName,
  picking = false,
  start = "geojson",
  focusLinkId,
  focusFeatureId,
  oncreated,
  oncancel,
  onpick,
  oncancelpick,
  onrepair,
  onopen,
  onstate,
}: {
  focused?: boolean;
  frame?: {
    canvasName: string;
    navigation: Snippet<[boolean]>;
    frameList: Snippet;
    frameDetails: Snippet;
    editStage: Snippet<[Snippet, Snippet, boolean]>;
    focusMode: boolean;
    toggleFocus: () => void;
    images: () => CanvasImage[];
    committed: () => void;
    importFile: () => void;
    copyToFrame: (ids: string[]) => void;
    takeCopiedIds: () => string[] | undefined;
    positionImage: (file: import("../canvas/imports").BackgroundPlacement) => void;
    draft?: CommandStack;
    preview: (document: import("../editor").MapDocument) => void;
    save: () => Promise<boolean>;
  };
  suspended?: boolean;
  session: NativeVectorSession;
  mapId?: string;
  mapName?: string;
  picking?: boolean;
  start?: "import" | "geojson";
  focusLinkId?: string;
  focusFeatureId?: string;
  oncreated?: (map: Entity) => void;
  oncancel?: () => void;
  oncancelpick?: () => void;
  onrepair?: (linkId: string) => void;
  onpick?: (anchor: MapAnchor) => void;
  onopen?: (entityId: string) => void;
  onstate?: (status: string, detail: unknown) => void;
} = $props();

let host = $state<HTMLDivElement | null>(null);
let editor = $state.raw<MapAdapter | null>(null);
let commandStack = $state.raw<CommandStack | null>(null);
let canUndo = $state(false);
let canRedo = $state(false);
let derivedPhysical = $state<VectorFeatureCollection>({ type: "FeatureCollection", features: [] });
let physicalProductsReady = false;
let physicalHydrology = $state<PhysicalHydrologyProducts | null>(null);
let physicalClimate = $state<PhysicalClimateProducts | null>(null);
let physicalHazards = $state<PhysicalHazardProducts | null>(null);
let draft = $state<VectorFeatureCollection>({ type: "FeatureCollection", features: [] });
let loaded = $state<VectorFeatureCollection>({ type: "FeatureCollection", features: [] });
let layers = $state<MapLayerDefinition[]>([]);
let layersField = $state<FieldValue | null>(null);
let mapField = $state<FieldValue | null>(null);
let sourceAsset = $state<Asset | null>(null);
let activeLayerId = $state<string | null>(null);
let tool = $state<VectorDrawMode>("static");
let sketch = $state<SketchProgress | null>(null);
let vertex = $state<VertexState | null>(null);
let overlaps = $state<string[]>([]);
let shapeDropTarget = $state<string | null>(null);
let draggingShapes = $state(0);
let lastDrawTool = $state<VectorDrawMode | null>(null);
const toolNames: Record<VectorDrawMode, string> = {
  static: "Hand",
  select: "Select",
  "edit-points": "Edit points",
  point: "Point",
  linestring: "Line",
  polygon: "Region",
  rectangle: "Rectangle",
  freehand: "Freehand",
  trace: "Trace edge",
  landmass: "Landmass",
  "measure-distance": "Distance",
  "measure-length": "Length",
  "measure-area": "Area",
};
const drawingTools = new Set<VectorDrawMode>(["point", "polygon", "linestring", "rectangle", "freehand", "trace"]);
let spacePanning = $state(false);
let featureClipboard = $state<VectorFeature[]>([]);
let editorState = $state<VectorEditorState>(initialVectorEditorState());
let busy = $state(false);
let recoveryPath = $state("");
let notice = $state("");
let renamingId = $state<string | null>(null);
let selectedFeature = $state<VectorFeature | null>(null);
let selectedFeatureIds = $state<string[]>([]);
let featureSearch = $state("");
let searchOpen = $state(false);
let customKey = $state("");
let customValue = $state("");
let draggingLayerId = $state<string | null>(null);
let openMenuLayerId = $state<string | null>(null);
let openCustomizeLayerId = $state<string | null>(null);
let openRasterMenuId = $state<string | null>(null);
let defaultView = $state({ center: [0, 0] as [number, number], zoom: 1, rotation: 0 });
let coordinateSpace = $state<MapCoordinateSpace>(PHYSICAL_COORDINATE_SPACE);
let rasterAssets = $state(new Map<string, { url: string; width: number; height: number; canvas: HTMLCanvasElement }>());
let rastersCollapsed = $state(false);
let calibrateMetres = $state<number | undefined>();
let mountedSpaceKey = $state("");
let fullscreen = $state(false);
let physicalMap = $state(false);
let immutablePhysicalLayerIds = $state<Set<string>>(new Set());
let epochOffsetYears = $state(0);
let appliedEpochOffsetYears = $state(0);
let epochBusy = $state(false);
let epochError = $state("");
const epochPending = $derived(epochOffsetYears !== appliedEpochOffsetYears);
let epochPhase = $state("");
let epochProgress = $state<{ completed: number; total: number } | null>(null);
let activeEpochRequestId = "";
let epochRequest = 0;
let epochTimer: ReturnType<typeof setTimeout> | undefined;
let eventKind = $state<PhysicalNaturalEventKind>("earthquake");
let eventStartYears = $state(-10_000);
let eventEndYears = $state(10_000);
let eventMaxEvents = $state(8);
let eventHazardSeed = $state(7_331);
let eventBusy = $state(false);
let eventNotice = $state("");
let eventRequestId = $state<string | null>(null);
let eventRequestSignature = $state("");
let atlasOpen = $state(false);
let atlasSupported = $state(false);
let studioOpen = $state(false);
let studioSupported = $state(false);
let studioExport = $state<AtlasRenderRequest | null>(null);
let lastExportSelection = $state<ExportSelection | null>(null);
let studioStage = $state("");
let studioApi = $state.raw<StudioApi | null>(null);
let studioView = $state.raw<StudioView | undefined>();
let studioLoading = $state(false);
let loadFailed = $state(false);
let pinsFailed = $state(false);
let capabilitiesFailed = $state(false);
let navigationNotice = $state("");
let repairLink = $state<string | null>(null);
let unresolvedLinks = new Set<string>();
let physicalSpot: MapPoint | undefined;
let geometryPreview = $state<GeometryPreview | null>(null);
let geometryJob = $state<AbortController | null>(null);
let geometryJobGeneration = 0;
let operationProgress = $state<GeometryOpProgress | null>(null);
let measureReadout = $state("");
let snapVertex = $state(true);
let snapEdge = $state(true);
let snapIntersection = $state(true);
let snapConfigOpen = $state(false);
let snapTargetLayerIds = $state(new Set<string>());
let bufferDistance = $state("10");
let simplifyTolerance = $state("0.5");
let operationNotice = $state("");
let layersCollapsed = $state(false);
let creatingOverlay = $state(false);
let overlayCreateName = $state("");
let landmassSelection = $state<LandmassSelection | null>(null);
let includeOccupied = $state(false);
let landmassHover = $state<LandmassSelection | null>(null);
let landmassHoverTimer: ReturnType<typeof setTimeout> | undefined;
let landmassHoverRequest = 0;
let landmassHint = $state("");
let landmassBusy = $state(false);
let landmassRequest = 0;
let landGeometryCache: {
  mapId: string;
  epoch: number;
  generation: string;
  proposal: AtlasRegionProposal;
} | null = null;
const landmassWorldKey = $derived(
  JSON.stringify(
    mapField?.value && typeof mapField.value === "object" && "generation" in mapField.value
      ? (mapField.value as { generation?: unknown }).generation
      : null,
  ),
);
let historyCollapsed = $state(true);
let sidebarWidth = $state(300);
let editorWidth = $state(0);
let showPanel = $state<boolean | undefined>();
const panelOpen = $derived(physicalMap || (showPanel ?? (editorWidth === 0 || editorWidth > 760)));
const wideFrame = $derived(!!frame && !frame.focusMode && !suspended && panelOpen && editorWidth >= 1130);
let detachLayerId = $state<string | null>(null);
let detachError = $state("");

let loadGeneration = 0;
let saveGeneration = 0;
const objectUrls: string[] = [];
let featureLinks = $state(new Map<string, { entityId: string; locationId: string; label: string | null }>());
let linkAnchors = $state(new Map<string, MapAnchor>());
let layersFieldRevision = "";
let linkTool = $state<HTMLButtonElement>();
let linkPanelOpen = $state(false);
let linkCompleted = $state(false);
let linkArming = $state(false);
let linkAnchor = $state<MapAnchor | null>(null);
let pinsReady = $state(false);

const SIDEBAR_MIN = 180;
const SIDEBAR_MAX = 520;

const overlayBook = $derived(layerBookGroups(layers));
const overlayLayers = $derived(overlayBook.overlays);
const physicalBookLayers = $derived(overlayBook.base);
const listedLayers = $derived([...overlayLayers, ...physicalBookLayers]);
const drawingLayers = $derived(listedLayers.filter(layerAcceptsEdits));
const shapesByLayer = $derived.by(() => {
  const groups = new Map<string, VectorFeature[]>();
  for (const feature of draft.features) {
    const id = featureLayerId(feature);
    if (!groups.has(id)) groups.set(id, []);
    groups.get(id)!.push(feature);
  }
  return groups;
});
const selectedIds = $derived(new Set(selectedFeatureIds));
const baseShapes = $derived(shapesByLayer.get(BASE_LAYER_ID) ?? []);
const implicitBase = $derived(
  !physicalMap && baseShapes.length > 0 && !layers.some((layer) => layer.id === BASE_LAYER_ID),
);
const layerCount = $derived(listedLayers.length + Number(implicitBase));
const shapeCount = $derived(uiFeatureCollection().features.length);
const overlayFeatures = $derived(
  draft.features.filter((feature) => overlayLayers.some((layer) => layer.id === feature.properties.daena.layerId)),
);
const overlayAuthoring = $derived.by((): AtlasOverlayAuthoring | null => {
  if (!commandStack) return null;
  return {
    layers: overlayLayers,
    features: overlayFeatures,
    activeLayerId: overlayLayers.some((layer) => layer.id === activeLayerId)
      ? activeLayerId
      : (overlayLayers[0]?.id ?? null),
    dirty,
    canUndo,
    canRedo,
    busy,
    createLayer: createOverlayLayer,
    setActiveLayer: setOverlayActiveLayer,
    renameLayer: renameOverlayLayer,
    deleteLayer: deleteOverlayLayer,
    setVisible: setOverlayVisible,
    updateLayerStyle: updateOverlayLayerStyle,
    updateLayerOpacity: setOverlayOpacity,
    addFeature: addOverlayFeature,
    routeFeatures: commandStack.document.collection.features.filter(
      (feature) => featureSemanticType(feature) === "route",
    ),
    addRoute: persistAuthoredRoute,
    renameFeature: renameOverlayFeature,
    updateFeatureStyle: updateOverlayFeatureStyle,
    deleteFeatures: deleteOverlayFeatures,
    undo: undoEdit,
    redo: redoEdit,
    save,
  };
});
const listedRasters = $derived.by(() => {
  // A command mutates the stack in place. Each sync publishes a fresh layer snapshot.
  void layers;
  return commandStack ? listedBackgrounds(commandStack.document) : backgroundsFromDescriptor(mapField?.value);
});
const unitsLabel = $derived(measurementSummary(coordinateSpace, $ui));
let snapEnabled = $state(true);
let sketchSnapPaused = $state(false);
const selectedOpFeatures = $derived.by(() => {
  if (!commandStack || !selectedFeatureIds.length) return [];
  const byId = new Map(commandStack.document.collection.features.map((feature) => [feature.id, feature]));
  return selectedFeatureIds.map((id) => byId.get(id)).filter((feature): feature is VectorFeature => Boolean(feature));
});
const linkedEntityNames = $derived(
  new Map([...featureLinks].map(([featureId, link]) => [featureId, link.label || link.entityId])),
);
const mapSearchIndex = $derived(buildMapSearchIndex(uiFeatureCollection(), layers, linkedEntityNames));
const mapSearchResults = $derived(searchMapFeatures(mapSearchIndex, featureSearch));
const selectedFeatures = $derived(uiFeatureCollection().features.filter((feature) => selectedIds.has(feature.id)));
const overlapChoices = $derived.by(() => {
  if (overlaps.length < 2 || !selectedFeatureIds.some((id) => overlaps.includes(id))) return [];
  const byId = new Map(draft.features.map((shape, index) => [shape.id, { shape, index }]));
  return overlaps.flatMap((id) => {
    const match = byId.get(id);
    if (!match) return [];
    const { shape, index } = match;
    const layer = layers.find((item) => item.id === featureLayerId(shape));
    if (layer?.defaultVisible === false || (tool === "select" && !layerAcceptsEdits(layer))) return [];
    return [
      {
        id,
        label: `${featureName(shape) || shape.geometry.type + " " + (index + 1)} · ${layer?.name ?? "Imported geography"}`,
      },
    ];
  });
});
function effectiveStyle(feature: VectorFeature) {
  const layer = layers.find((item) => item.id === featureLayerId(feature));
  return {
    ...DEFAULT_VECTOR_LAYER_STYLE,
    ...(layer && isVectorLayer(layer) ? layer.style : {}),
    ...feature.properties.daena.style,
  };
}
const selectionStyles = $derived(selectedFeatures.map(effectiveStyle));
const mixedStyle = $derived.by(() => {
  const mixed = new Set<keyof MapStyleV2>();
  for (const key of ["fill", "stroke", "fillOpacity", "strokeOpacity", "strokeWidth", "pointRadius", "icon"] as const) {
    if (selectionStyles.some((style) => style[key] !== selectionStyles[0][key])) mixed.add(key);
  }
  return mixed;
});
const styleSource = $derived.by(() => {
  const count = selectedFeatures.filter((f) => f.properties.daena.style || f.properties.daena.label).length;
  return count === 0 ? "Layer style" : count === selectedFeatures.length ? "Shape override" : "Mixed overrides";
});
const mixedLayers = $derived(selectedFeatures.some((f) => featureLayerId(f) !== featureLayerId(selectedFeatures[0])));
const mixedTypes = $derived(
  selectedFeatures.some((f) => featureSemanticType(f) !== featureSemanticType(selectedFeatures[0])),
);
const selectionReadOnly = $derived(
  selectedFeatures.some((feature) => !layerAcceptsEdits(layers.find((layer) => layer.id === featureLayerId(feature)))),
);
const detachLayer = $derived(
  detachLayerId ? (layers.find((layer) => layer.id === detachLayerId && isVectorLayer(layer)) ?? null) : null,
);
const viewMaxZoom = $derived(maxZoomForCoordinateSpace(coordinateSpace));
const brandIcon = $derived((physicalMap ? Mountain : MapIcon) as Component);
const iconProps = { size: 15, strokeWidth: 1.8, "aria-hidden": true } as const;

const activeLayer = $derived(layers.find((layer) => layer.id === activeLayerId) ?? null);
const canDraw = $derived(
  layerAcceptsEdits(activeLayer ?? undefined) &&
    !picking &&
    !linkArming &&
    !immutablePhysicalLayerIds.has(activeLayer?.id ?? ""),
);
const rasterLayerCount = $derived(layers.filter(isRasterLayer).length);
const pickArmed = $derived(Boolean(picking || linkArming));
const dirty = $derived(editorState.dirty);
const diagnostic = $derived(editorState.diagnostic);
const diagnosticCode = $derived(editorState.diagnosticCode);
const conflict = $derived(editorState.conflict);

function runtimeBackgrounds(): RuntimeBackground[] {
  if (physicalMap) {
    const physical = rasterAssets.get("physical");
    if (!physical) return [];
    return [
      {
        id: "physical",
        url: physical.url,
        canvas: physical.canvas,
        width: physical.width,
        height: physical.height,
        extent: extentOf(PHYSICAL_COORDINATE_SPACE),
        visible: true,
        locked: true,
        opacity: 1,
        order: 0,
      },
    ];
  }
  return listedRasters.flatMap((ref) => {
    const loaded = rasterAssets.get(ref.assetId);
    if (!loaded) return [];
    return [
      {
        id: ref.id,
        url: loaded.url,
        canvas: loaded.canvas,
        width: loaded.width,
        height: loaded.height,
        extent: [ref.extent[0], ref.extent[1], ref.extent[2], ref.extent[3]] as [number, number, number, number],
        visible: ref.visible,
        locked: ref.locked,
        opacity: ref.opacity,
        order: ref.order,
      },
    ];
  });
}

function renderedCollection(authored: VectorFeatureCollection): VectorFeatureCollection {
  if (!physicalMap) return authored;
  return {
    type: "FeatureCollection",
    features: [...derivedPhysical.features, ...authored.features],
  };
}

function physicalDerivedLayersVisible(): boolean {
  return layers.some((layer) => isPhysicalDerivedLayerId(layer.id) && layer.defaultVisible);
}

/** OpenLayers only needs derived vectors when a derived layer is visible; the raster paints them otherwise. */
function openLayersCollection(): VectorFeatureCollection {
  if (!commandStack) return draft;
  const authored = commandStack.document.collection;
  if (!physicalMap || !physicalDerivedLayersVisible()) return authored;
  return renderedCollection(authored);
}

function uiFeatureCollection(): VectorFeatureCollection {
  if (!physicalMap || !commandStack) return draft;
  return commandStack.document.collection;
}

function runtimeLayerRasters(): Map<string, RasterLayerSource> {
  const next = new Map<string, RasterLayerSource>();
  for (const layer of layers) {
    if (!isRasterLayer(layer)) continue;
    const loaded = rasterAssets.get(layer.rasterAssetId);
    if (!loaded) continue;
    next.set(layer.rasterAssetId, { url: loaded.url, canvas: loaded.canvas });
  }
  return next;
}

function applyCoordinateSpaceFromDescriptor(descriptor: unknown, options?: { restoreView?: boolean }) {
  coordinateSpace = physicalMap ? PHYSICAL_COORDINATE_SPACE : coordinateSpaceFromDescriptor(descriptor);
  if (options?.restoreView !== false) {
    defaultView = defaultViewFromDescriptor(descriptor, coordinateSpace);
  }
}

async function decodeRasterBytes(
  bytes: number[] | Uint8Array,
  mimeType: string,
  generation: number,
): Promise<{ url: string; width: number; height: number; canvas: HTMLCanvasElement } | null> {
  const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: mimeType }));
  objectUrls.push(url);
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => {
      if (generation !== loadGeneration) {
        resolve(null);
        return;
      }
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth;
      canvas.height = image.naturalHeight;
      const context = canvas.getContext("2d");
      if (!context) {
        reject(new Error($ui("Could not decode the imported map image")));
        return;
      }
      context.drawImage(image, 0, 0);
      resolve({ url, width: image.naturalWidth, height: image.naturalHeight, canvas });
    };
    image.onerror = () => reject(new Error($ui("Could not decode the imported map image")));
    image.src = url;
  });
}

function clearRasterAssets() {
  for (const url of objectUrls) URL.revokeObjectURL(url);
  objectUrls.length = 0;
  rasterAssets = new Map();
  physicalHydrology = null;
  physicalClimate = null;
  physicalHazards = null;
}

function ensurePhysicalLockedClimateLayers(parsed: MapLayerDefinition[]): MapLayerDefinition[] {
  if (!physicalMap) return parsed;
  let next = dropRetiredPhysicalLayers(parsed);
  if (!next.some((layer) => layer.id === "winds")) {
    next = [
      ...next,
      {
        id: "winds",
        kind: "vector",
        name: "Winds",
        order: 14,
        defaultVisible: false,
        locked: true,
        opacity: 1,
        blendMode: "normal",
        selector: {},
        style: { fill: "#d69434", fillOpacity: 0.18, stroke: "#f2d9a8", strokeWidth: 0.7, pointRadius: 2 },
      },
    ];
  }
  if (!next.some((layer) => layer.id === "earthquake-hazard")) {
    next = [
      ...next,
      {
        id: "earthquake-hazard",
        kind: "vector",
        name: "Earthquake hazard",
        order: 16,
        defaultVisible: false,
        locked: true,
        opacity: 1,
        blendMode: "normal",
        selector: {},
        style: { fill: "#d86a5c", fillOpacity: 0.2, stroke: "#f0b0a6", strokeWidth: 0.6, pointRadius: 2 },
      },
    ];
  }
  if (!next.some((layer) => layer.id === "volcanic-hazard")) {
    next = [
      ...next,
      {
        id: "volcanic-hazard",
        kind: "vector",
        name: "Volcanic hazard",
        order: 17,
        defaultVisible: false,
        locked: true,
        opacity: 1,
        blendMode: "normal",
        selector: {},
        style: { fill: "#e09a4a", fillOpacity: 0.2, stroke: "#f3cf9a", strokeWidth: 0.6, pointRadius: 2 },
      },
    ];
  }
  if (!next.some((layer) => layer.id === "volcanic-centers")) {
    next = [
      ...next,
      {
        id: "volcanic-centers",
        kind: "vector",
        name: "Volcanoes",
        order: 18,
        defaultVisible: false,
        locked: true,
        opacity: 1,
        blendMode: "normal",
        selector: {},
        style: { fill: "#f0a050", fillOpacity: 0.8, stroke: "#3a2418", strokeWidth: 0.7, pointRadius: 2.4 },
      },
    ];
  }
  return next;
}

function physicalRasterPaintOptions(): PhysicalRasterPaintOptions {
  const climate = physicalClimate;
  const hazards = physicalHazards;
  return {
    iceVisible: layers.find((layer) => layer.id === "ice")?.defaultVisible ?? true,
    lakesVisible: layers.find((layer) => layer.id === "lakes")?.defaultVisible ?? true,
    windsVisible: Boolean(climate) && (layers.find((layer) => layer.id === "winds")?.defaultVisible ?? false),
    earthquakeHazardVisible:
      Boolean(hazards) && (layers.find((layer) => layer.id === "earthquake-hazard")?.defaultVisible ?? false),
    volcanicHazardVisible:
      Boolean(hazards) && (layers.find((layer) => layer.id === "volcanic-hazard")?.defaultVisible ?? false),
    volcanicSourcesVisible:
      Boolean(hazards) && (layers.find((layer) => layer.id === "volcanic-centers")?.defaultVisible ?? false),
    climateBiomeClass: climate?.biomeClass,
    climateWindEastMilli: climate?.windEastMilli,
    climateWindNorthMilli: climate?.windNorthMilli,
    climateWindEastNhSummerMilli: climate?.windEastNhSummerMilli,
    climateWindNorthNhSummerMilli: climate?.windNorthNhSummerMilli,
    climateWindEastNhWinterMilli: climate?.windEastNhWinterMilli,
    climateWindNorthNhWinterMilli: climate?.windNorthNhWinterMilli,
    earthquakeHazardPpm: hazards?.earthquakeHazardPpm,
    volcanicHazardPpm: hazards?.volcanicHazardPpm,
    volcanicSources: hazards?.volcanicSources,
  };
}

function rebuildPhysicalRaster() {
  if (!physicalHydrology) return;
  const canvas = paintPhysicalSurface(physicalHydrology, physicalRasterPaintOptions());
  rasterAssets = new Map(rasterAssets).set("physical", {
    url: "",
    width: physicalHydrology.width,
    height: physicalHydrology.height,
    canvas,
  });
  editor?.syncBackgrounds(runtimeBackgrounds());
  noteIceLakesVisibility();
}

const physicalRasterLayerVisibility = $derived.by(() => ({
  ice: layers.find((layer) => layer.id === "ice")?.defaultVisible ?? true,
  lakes: layers.find((layer) => layer.id === "lakes")?.defaultVisible ?? true,
  winds: layers.find((layer) => layer.id === "winds")?.defaultVisible ?? false,
  earthquakes: layers.find((layer) => layer.id === "earthquake-hazard")?.defaultVisible ?? false,
  volcanoes: layers.find((layer) => layer.id === "volcanic-hazard")?.defaultVisible ?? false,
  sources: layers.find((layer) => layer.id === "volcanic-centers")?.defaultVisible ?? false,
}));

function iceLakesVisibilityKey(): string {
  const { ice, lakes, winds, earthquakes, volcanoes, sources } = physicalRasterLayerVisibility;
  return `${ice}:${lakes}:${winds}:${earthquakes}:${volcanoes}:${sources}`;
}

let lastIceLakesVisibilityKey = "";

function rebuildPhysicalRasterIfIceLakesChanged() {
  if (!physicalMap || !physicalHydrology || studioOpen) return;
  const key = iceLakesVisibilityKey();
  if (key === lastIceLakesVisibilityKey) return;
  lastIceLakesVisibilityKey = key;
  rebuildPhysicalRaster();
}

function noteIceLakesVisibility() {
  lastIceLakesVisibilityKey = iceLakesVisibilityKey();
}

function featureFallbackPoint(feature: VectorFeature | null): [number, number] {
  if (!feature) return authoredToNormalized(defaultView.center[0], defaultView.center[1], coordinateSpace);
  const positions = feature.geometry.coordinates.flat(Infinity) as number[];
  if (positions.length < 2) return authoredToNormalized(defaultView.center[0], defaultView.center[1], coordinateSpace);
  return authoredToNormalized(positions[0], positions[1], coordinateSpace);
}

function pickAnchorFor(feature: VectorFeature): MapAnchor {
  return {
    kind: "provider-feature",
    provider: physicalMap ? "daena-physical" : VECTOR_PROVIDER,
    featureKind: "geojson-feature",
    featureId: feature.id,
    fallbackPoint: featureFallbackPoint(feature),
  };
}

function closeLinkPanel() {
  linkPanelOpen = false;
  linkArming = false;
  linkAnchor = null;
  if (!picking) applyCanvasMode();
}

function openLinkPanel(anchor: MapAnchor) {
  linkCompleted = false;
  linkAnchor = anchor;
  linkArming = false;
  linkPanelOpen = true;
  editor?.setMode("static");
}

function requestLinkFromToolbar() {
  if (!mapId || studioOpen) return;
  if (linkArming) {
    linkArming = false;
    if (!linkAnchor) linkPanelOpen = false;
    if (!picking) applyCanvasMode();
    return;
  }
  if (selectedFeature) {
    openLinkPanel(pickAnchorFor(selectedFeature));
    return;
  }
  if (linkAnchor && linkPanelOpen) {
    linkArming = true;
    editor?.setMode("static");
    return;
  }
  linkPanelOpen = true;
  linkArming = true;
  linkAnchor = null;
  editor?.setMode("static");
}

let linkEdits = $state.raw<LocationEdit[]>([]);
const changeLocation: ChangeLocation = async (entityId, change) => {
  const stack = commandStack;
  if (!stack || busy) throw new Error("Wait for the current map operation to finish.");
  const before = stack.document;
  const fields = before.linkMutations?.some((e) => e.entityId === entityId) ? [] : await project.listFields(entityId);
  if (stack !== commandStack || before !== stack.document || busy) throw new Error("The map changed. Try again.");
  const field = fields.find((f) => f.namespace === "maps" && f.key === "locations");
  dispatchCommand(locationCommand(editLocations(before.linkMutations ?? [], entityId, field, change)));
};

let pinRequest = 0;
async function refreshFeatureLinks() {
  if (!mapId) return;
  const request = ++pinRequest;
  try {
    const pins = await project.listMapPins(mapId);
    if (request !== pinRequest) return;
    pinsFailed = false;
    applyFeatureLinks(previewPins(mapId, pins, linkEdits));
  } catch {
    // A read error says nothing about whether the saved feature still exists.
    if (request === pinRequest) pinsFailed = true;
  }
}

function applyFeatureLinks(
  pins: Array<{
    id: string;
    entityId: string;
    anchor?: unknown;
    resolution?: string;
    anchorKind?: string;
    provider?: string | null;
    featureKind?: string | null;
    featureId?: string | null;
    label?: string | null;
    bounds?: [number | null, number | null, number | null, number | null];
  }>,
) {
  const nextFeatureLinks = new Map<string, { entityId: string; locationId: string; label: string | null }>();
  const nextAnchors = new Map<string, MapAnchor>();
  unresolvedLinks = new Set(pins.filter((pin) => pin.resolution === "unresolved").map((pin) => pin.id));
  for (const pin of pins) {
    let anchor: MapAnchor | null = null;
    const raw = pin.anchor;
    if (raw && typeof raw === "object" && "kind" in raw) {
      const candidate = raw as MapAnchor;
      if (candidate.kind === "provider-feature" && typeof candidate.featureId === "string") {
        anchor = candidate;
      } else if (candidate.kind === "point" && Array.isArray(candidate.point) && candidate.point.length >= 2) {
        anchor = {
          kind: "point",
          point: [Number(candidate.point[0]), Number(candidate.point[1])],
        };
      }
    }
    if (!anchor && pin.anchorKind === "provider-feature" && typeof pin.featureId === "string") {
      const minX = pin.bounds?.[0];
      const minY = pin.bounds?.[1];
      const maxX = pin.bounds?.[2];
      const maxY = pin.bounds?.[3];
      const fallbackPoint: [number, number] =
        typeof minX === "number" && typeof minY === "number" && typeof maxX === "number" && typeof maxY === "number"
          ? [(minX + maxX) / 2, (minY + maxY) / 2]
          : [NaN, NaN];
      anchor = {
        kind: "provider-feature",
        provider: pin.provider || VECTOR_PROVIDER,
        featureKind: pin.featureKind || "feature",
        featureId: pin.featureId,
        fallbackPoint,
      };
    }
    if (
      !anchor &&
      pin.anchorKind === "point" &&
      typeof pin.bounds?.[0] === "number" &&
      typeof pin.bounds?.[1] === "number"
    ) {
      anchor = {
        kind: "point",
        point: [pin.bounds[0] as number, pin.bounds[1] as number],
      };
    }
    if (!anchor) continue;
    nextAnchors.set(pin.id, anchor);
    if (anchor.kind === "provider-feature") {
      nextFeatureLinks.set(anchor.featureId, {
        entityId: pin.entityId,
        locationId: pin.id,
        label: typeof pin.label === "string" && pin.label.trim() ? pin.label.trim() : null,
      });
    }
  }
  featureLinks = nextFeatureLinks;
  linkAnchors = nextAnchors;
  pinsReady = true;
}

function firstPosition(feature: VectorFeature): MapPoint | undefined {
  let position: unknown = feature.geometry.coordinates;
  while (Array.isArray(position) && Array.isArray(position[0])) position = position[0];
  if (Array.isArray(position) && Number.isFinite(position[0]) && Number.isFinite(position[1])) {
    return [position[0], position[1]];
  }
}

function navigateToTarget(linkId?: string, requestedId?: string) {
  const anchor = linkId ? linkAnchors.get(linkId) : undefined;
  const featureId = anchor?.kind === "provider-feature" ? anchor.featureId : requestedId;
  const missing = () => {
    navigationNotice = linkId
      ? "This location could not be resolved. Its saved link is unchanged."
      : "This feature is no longer available on the map.";
    repairLink = linkId ?? null;
  };
  repairLink = null;
  navigationNotice = "";
  if (linkId && (!anchor || unresolvedLinks.has(linkId))) return missing();
  const feature = featureId ? draft.features.find((item) => item.id === featureId) : undefined;
  if (
    featureId &&
    !feature &&
    (requestedId || anchor?.kind !== "provider-feature" || anchor.featureKind === "geojson-feature")
  )
    return missing();
  const normalized =
    anchor?.kind === "point" ? anchor.point : anchor?.kind === "provider-feature" ? anchor.fallbackPoint : null;
  let point = feature && firstPosition(feature);
  if (!point && normalized?.length === 2 && normalized.every((n) => Number.isFinite(n) && n >= 0 && n <= 1)) {
    point = normalizedToAuthored(normalized[0], normalized[1], coordinateSpace);
  }
  if (!point) return missing();
  if (physicalMap) point = [wrapLongitude(point[0]), point[1]];
  if (studioOpen) {
    if (feature && overlayLayers.some((layer) => layer.id === featureLayerId(feature))) {
      setOverlayActiveLayer(featureLayerId(feature));
    }
    studioApi?.focus(point, featureId);
  } else if (editor) {
    if (feature) switchLayer(featureLayerId(feature));
    else editor.clearSelection();
    const selected = featureId && editor.focusFeature(featureId);
    const showPoint =
      !selected || layers.find((layer) => layer.id === feature?.properties.daena.layerId)?.defaultVisible === false;
    if (showPoint) editor.applyView(point, 4);
    if (physicalMap) physicalSpot = point;
    defaultView = editor.currentView();
    editor.markPoint(showPoint ? point : null);
  }
  if (featureId && !feature)
    navigationNotice = "Showing the saved location. Feature geometry may differ at this epoch.";
  else if (
    feature &&
    !studioOpen &&
    layers.find((layer) => layer.id === featureLayerId(feature))?.defaultVisible === false
  )
    navigationNotice = "This feature belongs to a hidden layer. Show its layer to see it.";
}

function publish(status: string, detail: unknown = null) {
  onstate?.(status, detail);
}

export async function leaveFrame() {
  if (frame) {
    if (busy) return false;
    const task = physicalTask();
    if (task) {
      notice = `Finish or cancel the ${task} before switching frames.`;
      return false;
    }
    editor?.flush();
    editor?.clearSelection();
    if (commandStack) frame.preview(commandStack.document);
    if (fullscreen) await setFullscreen(false);
  }
  return true;
}

async function requestBack() {
  if (await leaveFrame()) publish("back");
}

async function setFullscreen(enabled: boolean) {
  if (fullscreen === enabled) return;
  fullscreen = enabled;
  publish("fullscreen", { enabled });
  await tick();
  editor?.resize();
}

function toggleFullscreen() {
  void setFullscreen(!fullscreen);
}

function applyEditorEvent(event: Parameters<typeof reduceVectorEditor>[1]) {
  editorState = reduceVectorEditor(editorState, event);
  publish(editorState.status, {
    code: editorState.diagnosticCode || null,
    detail: editorState.diagnostic || null,
  });
}

function parseDerivedCollection(text: string): VectorFeatureCollection {
  let skipped = 0;
  const collection = parseVectorCollection(new TextEncoder().encode(text), {
    lenient: true,
    onSkipped: () => {
      skipped += 1;
    },
  });
  if (skipped > 0) {
    notice = $ui(skipped === 1 ? "{0} derived feature skipped because of degenerate geometry." : "{0} derived features skipped because of degenerate geometry.", skipped);
  }
  return collection;
}

function syncUiFromStack(restoreView = false, skipEditorSync = false) {
  if (!commandStack) return;
  const nextLinks = commandStack.document.linkMutations ?? [];
  if (nextLinks.length || linkEdits.length) {
    linkEdits = nextLinks;
    void refreshFeatureLinks();
  }
  const snap = commandStack.snapshot();
  const nextSnapEnabled = snapEnabledFromDescriptor(snap.document.descriptor);
  const snapChanged = nextSnapEnabled !== snapEnabled;
  snapEnabled = nextSnapEnabled;
  draft = renderedCollection(snap.document.collection);
  layers = snap.document.layers;
  if (!physicalMap && !activeLayer) {
    const replacement = drawingLayers[0];
    if (replacement) editor?.switchLayer(replacement.id);
    activeLayerId = replacement?.id ?? null;
    if (drawingTools.has(tool)) tool = "static";
  }
  if (mapField) {
    mapField = { ...mapField, value: snap.document.descriptor as FieldValue["value"] };
  }
  applyCoordinateSpaceFromDescriptor(snap.document.descriptor, { restoreView });
  canUndo = snap.canUndo;
  canRedo = snap.canRedo;
  const nextKey = coordinateSpaceKey(coordinateSpace);
  if (editor && nextKey !== mountedSpaceKey) {
    mountEditor();
  } else if (!skipEditorSync) {
    editor?.syncDocument(openLayersCollection(), layers, runtimeLayerRasters());
    editor?.syncBackgrounds(runtimeBackgrounds());
    if (restoreView) editor?.applyView(defaultView.center, defaultView.zoom, defaultView.rotation);
  } else if (restoreView) {
    editor?.applyView(defaultView.center, defaultView.zoom, defaultView.rotation);
  }
  if (snapChanged) syncSnapToEditor();
  rebuildPhysicalRasterIfIceLakesChanged();
  if (snap.dirty) applyEditorEvent({ type: "document-changed" });
  else applyEditorEvent({ type: "loaded" });
}

function dispatchCommand(command: MapCommand) {
  if (!commandStack) return;
  commandStack.apply(command);
  syncUiFromStack(command.kind === "SetCoordinateSpace", command.kind === "SetDefaultView");
}

function resetCommandStack(documentInput: {
  descriptor: unknown;
  layers: MapLayerDefinition[];
  collection: VectorFeatureCollection;
}) {
  const document = createMapDocument(documentInput);
  linkEdits = [];
  commandStack = new CommandStack(document);
  snapEnabled = snapEnabledFromDescriptor(document.descriptor);
  draft = renderedCollection(document.collection);
  layers = document.layers;
  loaded = cloneCollection(document.collection);
  canUndo = false;
  canRedo = false;
  applyEditorEvent({ type: "loaded" });
}

function undoEdit() {
  if (!commandStack?.canUndo()) return;
  commandStack.undo();
  syncUiFromStack(!physicalMap && !frame);
}

function redoEdit() {
  if (!commandStack?.canRedo()) return;
  commandStack.redo();
  syncUiFromStack(!physicalMap && !frame);
}

function deleteSelectedFeatures() {
  if (!commandStack || selectionReadOnly || sketch) return;
  const ids = editor?.selectedFeatureIds() ?? (selectedFeature ? [selectedFeature.id] : []);
  const command = captureDeleteFeatures(commandStack.document, ids);
  if (!command) return;
  dispatchCommand(command);
  selectedFeature = null;
  selectedFeatureIds = [];
  editor?.clearSelection();
}

function duplicateSelectedFeatures() {
  if (!commandStack || !editor || selectionReadOnly || sketch) return;
  const ids = editor.selectedFeatureIds();
  const selected = commandStack.document.collection.features.filter((feature) => ids.includes(feature.id));
  if (selected.length === 0) return;
  const [offsetX, offsetY] = duplicateOffset(coordinateSpace);
  const copies = selected.map((feature) => {
    const clone = cloneCollection({ type: "FeatureCollection", features: [feature] }).features[0];
    clone.id = crypto.randomUUID();
    clone.geometry = offsetGeometry(clone.geometry, offsetX, offsetY);
    return clone;
  });
  dispatchCommand(duplicateFeaturesCommand(copies));
  if (!physicalMap) editor.selectFeatureIds(copies.map((feature) => feature.id));
}

function copySelectedFeatures() {
  if (!commandStack || !editor) return;
  const ids = editor.selectedFeatureIds();
  const selected = commandStack.document.collection.features.filter((feature) => ids.includes(feature.id));
  if (selected.length === 0) return;
  featureClipboard = cloneCollection({ type: "FeatureCollection", features: selected }).features;
  const encoded = encodeFeatureClipboard(selected);
  void navigator.clipboard?.writeText(encoded).catch(() => undefined);
}

async function pasteFeatures() {
  if (!commandStack || !canDraw || !activeLayerId || !layerAcceptsEdits(activeLayer ?? undefined)) return;
  let source = featureClipboard;
  try {
    const text = await navigator.clipboard.readText();
    source = decodeFeatureClipboard(text) ?? source;
  } catch {
    source = featureClipboard;
  }
  if (source.length === 0) return;
  const [offsetX, offsetY] = duplicateOffset(coordinateSpace);
  const copies = copyFeaturesForPaste(source, offsetX, offsetY, activeLayerId);
  dispatchCommand(duplicateFeaturesCommand(copies));
  editor?.selectFeatureIds(copies.map((feature) => feature.id));
}

function selectAllFeatures() {
  if (!commandStack || !editor) return;
  const ids = selectableFeatureIds(commandStack.document.collection.features, layers, tool === "static");
  editor.selectFeatureIds(ids);
}

function renameSelectedFeature(name: string | null) {
  if (selectionReadOnly || !commandStack || !selectedFeature) return;
  const previous = featureName(selectedFeature);
  if (previous === name) return;
  dispatchCommand(setFeatureMetadataCommand(selectedFeature.id, name, previous));
  selectedFeature = {
    ...selectedFeature,
    properties: { daena: { ...selectedFeature.properties.daena, name } },
  };
}

function updateSelectedMetadata(
  build: (feature: VectorFeature) => Partial<VectorFeature["properties"]["daena"]>,
  label: string,
  coalesceKey?: string,
) {
  if (selectionReadOnly || !commandStack || selectedFeatures.length === 0) return;
  const next: Record<string, ReturnType<typeof selectedMetadataSnapshot>> = {};
  const previous: Record<string, ReturnType<typeof selectedMetadataSnapshot>> = {};
  for (const feature of selectedFeatures) {
    previous[feature.id] = selectedMetadataSnapshot(feature);
    next[feature.id] = { ...previous[feature.id], ...build(feature) };
  }
  const selectionKey = coalesceKey && JSON.stringify([coalesceKey, selectedFeatureIds]);
  dispatchCommand(setFeaturesMetadataByIdCommand(next, previous, label, selectionKey));
}

function setSelectedSemanticType(semanticType: VectorFeature["properties"]["daena"]["semanticType"]) {
  updateSelectedMetadata(() => ({ semanticType }), "Change semantic type", "feature-semantic-type");
}

function updateSelectedStyle(patch: Partial<MapStyleV2>) {
  updateSelectedMetadata(
    (feature) => ({ style: { ...(feature.properties.daena.style ?? {}), ...patch } }),
    "Edit feature style",
    `feature-style:${Object.keys(patch).join(",")}`,
  );
}

function updateSelectedLabel(patch: Partial<MapLabelV2>) {
  updateSelectedMetadata(
    (feature) => ({
      label: {
        ...(feature.properties.daena.label ?? effectiveStyle(feature).label ?? defaultFeatureLabel(feature)),
        ...patch,
      },
    }),
    "Edit feature label",
    `feature-label:${Object.keys(patch).join(",")}`,
  );
}

function clearSelectedOverrides() {
  updateSelectedMetadata(() => ({ style: null, label: null }), "Use layer style");
}

function addCustomProperty() {
  const key = customKey.trim();
  if (!key || !/^[A-Za-z][A-Za-z0-9_.-]{0,63}$/.test(key)) {
    notice =
      $ui("Custom property keys must start with a letter and contain only letters, numbers, dot, dash, or underscore.");
    return;
  }
  const value = customValue.trim();
  updateSelectedMetadata(
    (feature) => ({ custom: { ...feature.properties.daena.custom, [key]: value } }),
    "Set custom property",
    `feature-custom:${key}`,
  );
  customKey = "";
  customValue = "";
  notice = "";
}

function removeCustomProperty(key: string) {
  updateSelectedMetadata((feature) => {
    const custom = { ...feature.properties.daena.custom };
    delete custom[key];
    return { custom };
  }, "Remove custom property");
}

function selectShape(layer: VectorLayerDefinition | undefined, id: string, extend: boolean) {
  if (!editor || layer?.defaultVisible === false || sketch) return;
  overlaps = [];
  const ids = new Set(extend ? selectedFeatureIds : []);
  if (ids.has(id)) ids.delete(id);
  else ids.add(id);
  const editable = layerAcceptsEdits(layer) && (!extend || !selectionReadOnly);
  setTool(editable ? "select" : "static");
  editor.selectFeatureIds([...ids]);
}

function copyBaseShape() {
  const [source] = selectedFeatures;
  if (
    physicalMap ||
    !editor ||
    !commandStack ||
    !source ||
    featureLayerId(source) !== BASE_LAYER_ID ||
    selectedFeatures.length !== 1 ||
    draft.features.length >= VECTOR_MAX_FEATURES ||
    layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS
  )
    return;
  const { layer } = buildCreateLayer(commandStack.document, `Land copy ${drawingLayers.length + 1}`);
  const [copy] = copyFeaturesForPaste([source], 0, 0, layer.id);
  dispatchCommand(duplicateLayerCommand(BASE_LAYER_ID, layer, [copy]));
  switchLayer(layer.id);
  setTool("select");
  editor.selectFeatureIds([copy.id]);
  notice = "Editable copy selected. The original geography and its links are unchanged.";
}

function focusSearchResult(featureId: string, layerId: string) {
  if (!commandStack || !editor) return;
  const layer = layers.find((item) => item.id === layerId);
  if (layer && !layer.defaultVisible) {
    if (!physicalMap) return;
    dispatchCommand(setLayerVisibilityCommand(layer.id, true, false));
  }
  if (physicalMap) switchLayer(layerId);
  else setTool(layerAcceptsEdits(layers.find((item) => item.id === layerId)) ? "select" : "static");
  editor.focusFeature(featureId);
  searchOpen = false;
}

function renameShape(id: string, name: string | null) {
  const shape = commandStack?.document.collection.features.find((f) => f.id === id);
  if (!shape || sketch || !drawingLayers.some((layer) => layer.id === featureLayerId(shape))) return;
  const previous = featureName(shape);
  if (previous !== name) dispatchCommand(setFeatureMetadataCommand(id, name, previous));
}

function moveSelectedToLayer(layerId: string) {
  if (!commandStack || !editor || selectionReadOnly || sketch || !drawingLayers.some((layer) => layer.id === layerId))
    return;
  const ids = editor.selectedFeatureIds();
  if (!ids.length || selectedFeatures.every((shape) => featureLayerId(shape) === layerId)) return;
  const previousLayerIds = Object.fromEntries(selectedFeatures.map((shape) => [shape.id, featureLayerId(shape)]));
  dispatchCommand(moveFeaturesToLayerCommand(ids, layerId, previousLayerIds));
}

// Pointer capture keeps internal moves separate from native file drops and layer reordering.
function startShapeDrag(event: PointerEvent, layer: VectorLayerDefinition, id: string) {
  if (event.button !== 0 || sketch || busy || !layerAcceptsEdits(layer)) return;
  event.preventDefault();
  if (!selectedIds.has(id)) selectShape(layer, id, false);
  if (selectionReadOnly || !selectedIds.has(id)) return;
  const handle = event.currentTarget as HTMLElement;
  const panel = handle.closest(".map-layers-panel");
  const pointer = event.pointerId;
  handle.setPointerCapture(pointer);
  draggingShapes = selectedFeatureIds.length;
  function hit(event: PointerEvent) {
    const card = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-drawing-layer]");
    const target = card?.dataset.drawingLayer;
    return card && panel?.contains(card) && target && selectedFeatures.some((f) => featureLayerId(f) !== target)
      ? target
      : null;
  }
  function move(event: PointerEvent) {
    if (event.pointerId === pointer) shapeDropTarget = hit(event);
  }
  function end(event: PointerEvent) {
    if (event.pointerId !== pointer) return;
    handle.removeEventListener("pointermove", move);
    handle.removeEventListener("pointerup", end);
    handle.removeEventListener("lostpointercapture", end);
    shapeDropTarget = null;
    draggingShapes = 0;
    const target = event.type === "pointerup" ? hit(event) : null;
    if (target) moveSelectedToLayer(target);
  }
  handle.addEventListener("pointermove", move);
  handle.addEventListener("pointerup", end);
  handle.addEventListener("lostpointercapture", end);
}

function applyLayersField(field: FieldValue) {
  layersField = field;
  layersFieldRevision = field.revision;
  const parsed = ensurePhysicalLockedClimateLayers(parseVectorLayers(field.value));
  layers = parsed;
  if (commandStack) {
    commandStack.replaceDocument({
      ...commandStack.document,
      layers: parsed,
      descriptor:
        mapField?.value && typeof mapField.value === "object"
          ? (mapField.value as typeof commandStack.document.descriptor)
          : commandStack.document.descriptor,
    });
  }
}

function destroyEditor() {
  editor?.dispose();
  editor = null;
}

let mountingEditor = false;
let mountingPhysicalEditor = $state(false);

const mapViewLoading = $derived(
  busy || epochBusy || epochPending || mountingPhysicalEditor || (studioOpen && studioLoading),
);

async function ensurePhysicalEditorMounted() {
  await tick();
  if (studioOpen || !host || busy || mountingEditor || editor) {
    mountingPhysicalEditor = false;
    return;
  }
  mountingEditor = true;
  try {
    // Paint the loading overlay before mountEditor blocks the main thread.
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
    if (studioOpen || !host || busy) return;
    mountEditor();
  } finally {
    mountingEditor = false;
    mountingPhysicalEditor = false;
  }
}

function physicalTask() {
  if (editor?.hasSketch()) return "unfinished shape";
  if (linkArming || (linkPanelOpen && !linkCompleted)) return "location link";
  if (landmassSelection || landmassBusy) return "landmass selection";
  if (geometryPreview || geometryJob) return "geometry preview";
  return null;
}

async function finishPhysicalTool() {
  const task = physicalTask();
  if (task) {
    const generation = loadGeneration;
    const discard = await confirmDialog({
      title: "Discard the " + task + "?",
      message: "Completed map edits will be kept.",
      cancelLabel: "Continue editing",
      confirmLabel: "Discard",
      danger: true,
    });
    if (!discard || generation !== loadGeneration) return false;
    if (linkPanelOpen || linkArming) closeLinkPanel();
    if (landmassSelection || landmassBusy) clearLandmassSelection();
  }
  if (tool !== "static" || geometryPreview || geometryJob) setTool("static");
  return true;
}

async function setStudioOpen(next: boolean) {
  if (next === studioOpen) return true;
  if (busy || epochBusy || epochPending || loadFailed || (next && picking)) return false;
  if (next && !(await finishPhysicalTool())) return false;
  if (!next && studioApi && !(await studioApi.finishTool())) return false;
  if (next) {
    const camera = editor?.currentView() ?? defaultView;
    studioView = { settings: studioView?.settings, camera, inspection: physicalSpot };
    studioStage = "Opening Atlas Studio…";
    studioLoading = true;
    epochError = "";
    destroyEditor();
    mountingPhysicalEditor = false;
  } else {
    if (physicalMap && !physicalProductsReady) {
      const generation = loadGeneration;
      epochBusy = true;
      epochError = "";
      try {
        if (!(await preparePhysicalEditor(generation))) return false;
      } catch (cause) {
        if (generation === loadGeneration) epochError = cause instanceof Error ? cause.message : String(cause);
        return false;
      } finally {
        if (generation === loadGeneration) {
          epochBusy = false;
          epochPhase = "";
          epochProgress = null;
        }
      }
    }
    studioView = studioApi?.capture() ?? studioView;
    studioApi = null;
    const camera = studioView?.camera;
    physicalSpot = studioView?.inspection ?? (mapId ? (session.takePreviewLocation(mapId) ?? undefined) : undefined);
    // Mercator cannot centre on the last few degrees of latitude. Restore
    // the exact target in the geographic view unless the author panned away.
    const atPolarLimit =
      camera &&
      physicalSpot &&
      Math.abs(physicalSpot[1]) > 85 &&
      Math.abs(wrapLongitude(camera.center[0] - physicalSpot[0])) < 1e-5 &&
      Math.abs(camera.center[1] - Math.sign(physicalSpot[1]) * 85) < 1e-5;
    if (physicalSpot && (!camera || atPolarLimit)) {
      defaultView = { center: physicalSpot, zoom: camera?.zoom ?? Math.max(4, defaultView.zoom), rotation: 0 };
    } else if (camera) {
      defaultView = {
        center: [wrapLongitude(camera.center[0]), camera.center[1]],
        zoom: Math.max(0, camera.zoom),
        rotation: 0,
      };
    }
    mountingPhysicalEditor = true;
  }
  studioOpen = next;
  if (!next) await ensurePhysicalEditorMounted();
  return true;
}

async function retryAtlas() {
  if (!mapId || busy) return;
  const generation = loadGeneration;
  try {
    const capabilities = await project.atlasCapabilities(mapId);
    if (generation !== loadGeneration) return;
    capabilitiesFailed = false;
    atlasSupported = capabilities.supported;
    studioSupported = capabilities.supportsStudio;
    if (studioSupported && !picking) await setStudioOpen(true);
  } catch {
    if (generation === loadGeneration) capabilitiesFailed = true;
  }
}

function commitEpoch(offset: number) {
  if (busy || epochBusy || dirty) return;
  scheduleEpoch(offset);
}

function startSidebarResize(event: PointerEvent) {
  const handle = event.currentTarget;
  if (!(handle instanceof HTMLElement)) return;
  event.preventDefault();
  handle.setPointerCapture(event.pointerId);
  const originX = event.clientX;
  const originWidth = sidebarWidth;
  const onMove = (move: PointerEvent) => {
    sidebarWidth = Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, originWidth + (move.clientX - originX)));
  };
  const onUp = () => {
    handle.removeEventListener("pointermove", onMove);
    handle.removeEventListener("pointerup", onUp);
    editor?.resize();
  };
  handle.addEventListener("pointermove", onMove);
  handle.addEventListener("pointerup", onUp);
}

function handleHistoricalProgress(progress: PhysicalHistoricalProgress) {
  if (progress.mapEntityId !== mapId || progress.requestId !== activeEpochRequestId) return;
  epochPhase = progress.phase;
  epochProgress = { completed: progress.completed, total: progress.total };
}

function persistAuthoredRoute(feature: VectorFeature): string | null {
  const layerId = ensureRoadsLayer();
  if (!layerId) {
    if (layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS) {
      return `Layer count exceeds the budget of ${VECTOR_MAX_LAYERS}.`;
    }
    return "Could not create a Roads layer.";
  }
  dispatchCommand(
    createFeatureCommand({
      ...feature,
      properties: {
        ...feature.properties,
        daena: { ...feature.properties.daena, layerId },
      },
    }),
  );
  return null;
}

function ensureRoadsLayer(): string | null {
  if (!commandStack) return null;
  const existing = layers.find(
    (layer) =>
      isVectorLayer(layer) &&
      layer.name === "Roads" &&
      !layer.locked &&
      layer.defaultVisible &&
      !immutablePhysicalLayerIds.has(layer.id),
  );
  if (existing) {
    if (activeLayerId !== existing.id) switchLayer(existing.id);
    return existing.id;
  }
  if (layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS) return null;
  const built = buildCreateLayer(commandStack.document, "Roads");
  dispatchCommand(built.command);
  switchLayer(built.layer.id);
  return built.layer.id;
}

// Studio reads tiles directly. Only the Physical view needs the full
// historical raster and generated feature collection in the WebView.
async function preparePhysicalEditor(generation: number) {
  if (!mapId || !commandStack) return false;
  const requestId = crypto.randomUUID();
  activeEpochRequestId = requestId;
  epochPhase = $ui("Starting historical derivation");
  epochProgress = { completed: 0, total: 1 };
  const products = await project.physicalMapDerivedEpoch(mapId, appliedEpochOffsetYears, requestId);
  if (generation !== loadGeneration) return false;
  // A first switch can already have unsaved Studio overlays. Merge the
  // generated background with the current draft without resetting undo.
  applyHistoricalProducts(products);
  physicalProductsReady = true;
  return true;
}

function applyHistoricalProducts(products: PhysicalHistoricalProducts) {
  if (!commandStack) return;
  const physical = parseDerivedCollection(products.geojson);
  derivedPhysical = physical;
  physicalHydrology = products.hydrology;
  physicalClimate = products.climate;
  physicalHazards = products.hazards;
  rebuildPhysicalRaster();
  epochOffsetYears = products.epochOffsetYears;
  appliedEpochOffsetYears = products.epochOffsetYears;
  draft = renderedCollection(commandStack.document.collection);
  editor?.syncDocument(draft, layers, runtimeLayerRasters());
  editor?.syncBackgrounds(runtimeBackgrounds());
}

async function loadPhysicalEpoch(offset: number) {
  if (!mapId || !physicalMap || studioOpen || busy || commandStack?.isDirty()) {
    epochOffsetYears = appliedEpochOffsetYears;
    return;
  }
  const request = ++epochRequest;
  const requestId = crypto.randomUUID();
  activeEpochRequestId = requestId;
  epochBusy = true;
  epochPhase = $ui("Starting historical derivation");
  epochProgress = { completed: 0, total: 1 };
  epochError = "";
  try {
    const products = await project.physicalMapDerivedEpoch(mapId, offset, requestId);
    if (request !== epochRequest) return;
    if (commandStack && !commandStack.isDirty()) applyHistoricalProducts(products);
    else epochOffsetYears = appliedEpochOffsetYears;
    epochPhase = "";
    epochProgress = null;
  } catch (cause) {
    if (request !== epochRequest) return;
    epochOffsetYears = appliedEpochOffsetYears;
    epochPhase = "";
    epochProgress = null;
    epochError = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (request === epochRequest) epochBusy = false;
  }
}

async function materializePhysicalEvents() {
  if (!mapId || !physicalMap || eventBusy) return;
  const floodEpochYears = eventStartYears;
  const requestSignature = JSON.stringify(
    eventKind === "flood"
      ? [mapId, eventKind, floodEpochYears, eventMaxEvents]
      : [mapId, eventKind, eventStartYears, eventEndYears, eventMaxEvents, eventHazardSeed],
  );
  if (eventRequestSignature !== requestSignature) {
    eventRequestId = crypto.randomUUID();
    eventRequestSignature = requestSignature;
  }
  const requestId = eventRequestId ?? crypto.randomUUID();
  eventRequestId = requestId;
  eventBusy = true;
  eventNotice = $ui("Sampling and committing natural events…");
  try {
    const result = await project.physicalMaterializeEvents(
      mapId,
      {
        eventKind: eventKind,
        intervalStartYears: eventKind === "flood" ? floodEpochYears : eventStartYears,
        intervalEndYears: eventKind === "flood" ? floodEpochYears : eventEndYears,
        maxEvents: eventMaxEvents,
        hazardSeed: eventKind === "flood" ? 0 : eventHazardSeed,
      },
      { requestId },
    );
    eventNotice = result.events.length
      ? $ui(
          result.events.length === 1
            ? "Committed {0} {1} event · model {2} · {3}."
            : "Committed {0} {1} events · model {2} · {3}.",
          result.events.length,
          eventKind,
          result.modelLabel,
          eventKind === "flood"
            ? formatEpoch(floodEpochYears)
            : $ui("{0} to {1}", formatEpoch(eventStartYears), formatEpoch(eventEndYears)),
        )
      : eventKind === "flood"
        ? $ui("No overflowing basins at this epoch.")
        : $ui("No events sampled for this bounded interval and hazard seed.");
    eventRequestId = null;
    eventRequestSignature = "";
  } catch (cause) {
    eventNotice = cause instanceof Error ? cause.message : String(cause);
  } finally {
    eventBusy = false;
  }
}

function scheduleEpoch(offset: number) {
  epochOffsetYears = offset;
  epochError = "";
  if (epochTimer) clearTimeout(epochTimer);
  if (offset === appliedEpochOffsetYears) {
    epochTimer = undefined;
    return;
  }
  epochTimer = setTimeout(() => {
    epochTimer = undefined;
    void loadPhysicalEpoch(offset);
  }, 180);
}

// Keep each visited frame's history and revisions, but only one live renderer.
$effect(() => {
  if (!frame) return;
  if (suspended) untrack(destroyEditor);
  else if (!busy && !loadFailed && commandStack && host && !editor) untrack(mountEditor);
});

function mountEditor() {
  if (!host || suspended) return;
  destroyEditor();
  mountedSpaceKey = coordinateSpaceKey(coordinateSpace);
  const created = createMapAdapter(host, {
    get draft() {
      return openLayersCollection();
    },
    get layers() {
      return layers;
    },
    get rasters() {
      return runtimeLayerRasters();
    },
    get activeLayerId() {
      return activeLayerId;
    },
    coordinateSpace,
    showMapBounds: !!frame,
    drawingControls: physicalMap
      ? undefined
      : {
          isPanning: () => spacePanning,
          onSketch(next) {
            sketch = next;
            if (!next) sketchSnapPaused = false;
          },
          onVertex: (next) => (vertex = next),
          onOverlaps: (ids) => (overlaps = ids),
          onDrawn(id) {
            lastDrawTool = tool;
            setTool("select");
            editor?.selectFeatureIds([id]);
          },
          onEditPoints(id) {
            if (selectedFeatureIds.length === 1 && selectedFeatureIds[0] === id && !selectionReadOnly)
              setTool("edit-points");
          },
        },
    setActiveLayerId(id) {
      activeLayerId = id;
    },
    onCommand(payload) {
      if (!commandStack) return;
      if (payload.type === "replace-collection") {
        // The physical renderer also holds generated vectors. Only authored
        // features belong in the shared draft, its history and its save.
        let collection = payload.collection;
        if (physicalMap && derivedPhysical.features.length && physicalDerivedLayersVisible()) {
          const generated = new Set(derivedPhysical.features.map((feature) => feature.id));
          collection = { ...collection, features: collection.features.filter((feature) => !generated.has(feature.id)) };
        }
        if (frame) {
          const [left, bottom, right, top] = coordinateSpace.extent;
          const outside = collection.features.some((feature) => {
            const bounds = extentOfGeometry(feature.geometry);
            return bounds && (bounds[0] < left || bounds[1] < bottom || bounds[2] > right || bounds[3] > top);
          });
          if (outside) {
            notice = "Keep shapes inside the map boundary. The last edit was reverted.";
            editor?.syncDocument(openLayersCollection(), layers, runtimeLayerRasters());
            return;
          }
        }
        const command = captureReplaceCollection(commandStack.document, collection, payload.label, payload.coalesceKey);
        if (command) dispatchCommand(command);
        return;
      }
      if (payload.type === "set-view" && !physicalMap && !frame) {
        const previous = defaultViewFromDescriptor(commandStack.document.descriptor, coordinateSpace);
        if (
          previous.center[0] === payload.center[0] &&
          previous.center[1] === payload.center[1] &&
          previous.zoom === payload.zoom &&
          previous.rotation === payload.rotation
        ) {
          return;
        }
        defaultView = payload;
        dispatchCommand(setDefaultViewCommand(payload, previous));
      }
    },
    onDiagnostic(code, detail) {
      applyEditorEvent({ type: "save-failed", message: `${code}: ${detail}` });
      if (code === RENDERER_UNAVAILABLE) publish("error", { code, detail });
    },
    onSelect(feature) {
      selectedFeature = feature;
    },
    onSelectionChange(ids) {
      selectedFeatureIds = ids;
      if (tool === "edit-points" && ids.length !== 1) setTool("select");
      if (ids.length === 0) selectedFeature = null;
      if (tool === "measure-length" || tool === "measure-area") updateMeasureFromSelection();
    },
    onDoubleClick(featureId) {
      const linked = featureLinks.get(featureId);
      if (linked && onopen) onopen(linked.entityId);
    },
    get pickArmed() {
      return pickArmed;
    },
    onCoordinateClick(authored, modifiers) {
      if (tool !== "landmass") return false;
      clearLandmassHover();
      void selectLandmassAt(authored[0], authored[1], combineModeFromModifiers(modifiers.shiftKey, modifiers.altKey));
      return true;
    },
    onCoordinateHover(authored) {
      if (tool !== "landmass" || !authored) {
        clearLandmassHover();
        return;
      }
      scheduleLandmassHover(authored[0], authored[1]);
    },
    onMapPick(anchor) {
      if (physicalMap && anchor.kind === "provider-feature") anchor = { ...anchor, provider: "daena-physical" };
      if (picking && onpick) {
        onpick(anchor);
        return;
      }
      if (linkArming || linkPanelOpen) openLinkPanel(anchor);
    },
    get backgrounds() {
      return runtimeBackgrounds();
    },
    initialView: defaultView,
    onViewChange(next) {
      defaultView = next;
    },
    onMeasureReadout(readout) {
      measureReadout = readout?.label ?? "";
    },
    labelsVisible: physicalMap ? (layerId) => !isPhysicalDerivedLayerId(layerId) : true,
    allowLockedBoxSelection: physicalMap,
  });
  if ("error" in created) {
    applyEditorEvent({ type: "save-failed", message: `${created.error}: ${created.detail}` });
    publish("error", created);
    return;
  }
  editor = created;
  syncSnapToEditor();
  applyCanvasMode();
  const copies = frame?.takeCopiedIds();
  if (copies?.length) {
    setTool("select");
    editor.selectFeatureIds(copies);
    editor.fitSelection(copies);
  }
  paintLandmassPreview();
  if (physicalMap && physicalSpot) editor.markPoint(physicalSpot);
  requestAnimationFrame(() => editor?.resize());
  publish("ready", { liveEditors: liveMapAdapterCount(), renderer: "openlayers" });
}

export function importTarget() {
  return frame && !busy && !loadFailed && commandStack ? commandStack.document : null;
}

async function decodeStaged(image: CanvasImage) {
  const decoded = await decodeRasterBytes(imageBytes(image), image.mimeType, loadGeneration);
  if (!decoded) throw Error("The destination map changed while decoding.");
  rasterAssets = new Map(rasterAssets).set(image.id, decoded);
}

export async function applyImport(plan: ImportPlan) {
  if (physicalTask()) throw Error("Finish the current task before importing.");
  if (!commandStack || plan.base !== importTarget()) throw Error("The destination changed. Reopen the import preview.");
  if (plan.image) await decodeStaged(plan.image);
  if (plan.base !== importTarget()) throw Error("The destination changed while loading the image.");
  editor?.clearSelection();
  dispatchCommand(plan.command);
  if (plan.layerId) {
    switchLayer(plan.layerId);
    setTool("select");
  }
}

async function load() {
  if (!mapId) return;
  const generation = ++loadGeneration;
  pinRequest += 1;
  epochRequest += 1;
  if (epochTimer) clearTimeout(epochTimer);
  epochTimer = undefined;
  epochOffsetYears = appliedEpochOffsetYears;
  epochError = "";
  epochBusy = false;
  epochPhase = "";
  epochProgress = null;
  busy = true;
  loadFailed = false;
  pinsFailed = false;
  capabilitiesFailed = false;
  pinsReady = false;
  linkAnchors = new Map();
  featureLinks = new Map();
  try {
    if (frame?.draft) {
      for (const image of frame.images()) await decodeStaged(image);
      if (generation !== loadGeneration) return;
      commandStack = frame.draft;
      activeLayerId = commandStack.document.layers.find(layerAcceptsEdits)?.id ?? null;
      loaded = cloneCollection(commandStack.document.collection);
      syncUiFromStack(true);
      tool = activeLayerId && !draft.features.length ? "polygon" : "select";
      return;
    }
    const fields = await project.listFields(mapId);
    if (generation !== loadGeneration) return;
    const descriptorField = fields.find((field) => field.namespace === "maps" && field.key === "map");
    mapField = descriptorField ?? null;
    const descriptor = descriptorField?.value as {
      provider?: { id?: string };
      sourceAssetId?: string;
      authoredSourceAssetId?: string;
      defaultView?: { center?: [number, number]; zoom?: number };
    };
    physicalMap = descriptor?.provider?.id === "daena-physical";
    atlasSupported = false;
    atlasOpen = false;
    lastExportSelection = null;
    studioSupported = false;
    try {
      const capabilities = await project.atlasCapabilities(mapId);
      atlasSupported = capabilities.supported;
      studioSupported = capabilities.supportsStudio;
    } catch {
      capabilitiesFailed = physicalMap;
      atlasSupported = false;
      studioSupported = false;
    }
    if (generation !== loadGeneration) return;
    applyCoordinateSpaceFromDescriptor(descriptorField?.value);
    const nextLayersField = fields.find((item) => item.namespace === "maps" && item.key === "layers") ?? null;
    if (!nextLayersField) throw new Error($ui("maps:layers is missing"));
    applyLayersField(nextLayersField);
    const assets = await project.listAssets(mapId);
    if (generation !== loadGeneration) return;
    const sourceId = physicalMap ? descriptor?.authoredSourceAssetId : descriptor?.sourceAssetId;
    const source = assets.find((asset) => asset.id === sourceId);
    if (!source) throw new Error($ui("The vector source asset is missing"));
    sourceAsset = source;
    clearRasterAssets();
    const bytes = await project.readAssetBytes(source.id);
    if (generation !== loadGeneration) return;
    const collection = parseVectorCollection(bytes);
    if (physicalMap) {
      epochOffsetYears = 0;
      appliedEpochOffsetYears = 0;
      immutablePhysicalLayerIds = new Set([
        "base",
        "ocean",
        "land",
        "shelves",
        "bathymetric-contours",
        "tectonic-plates",
        "tectonic-boundaries",
        "bathymetry",
        "volcanic-centers",
        "earthquake-hazard",
        "volcanic-hazard",
        "lakes",
        "rivers",
        "watersheds",
        "islands",
        "ice",
        "winds",
        "earthquake-hazard",
        "volcanic-hazard",
        "volcanic-centers",
      ]);
    } else {
      immutablePhysicalLayerIds = new Set();
    }
    physicalProductsReady = false;
    derivedPhysical = { type: "FeatureCollection", features: [] };
    resetCommandStack({ descriptor: mapField?.value ?? {}, layers, collection });
    applyCoordinateSpaceFromDescriptor(mapField?.value);
    const backgroundRefs = backgroundsFromDescriptor(mapField?.value);
    const nextRasters = new Map(rasterAssets);
    for (const ref of backgroundRefs) {
      const asset = assets.find((item) => item.id === ref.assetId);
      if (!asset || nextRasters.has(asset.id)) continue;
      const previewBytes = await project.readAssetBytes(asset.id);
      if (generation !== loadGeneration) return;
      const decoded = await decodeRasterBytes(previewBytes, asset.mime_type, generation);
      if (generation !== loadGeneration) return;
      if (decoded) nextRasters.set(asset.id, decoded);
    }
    for (const layer of layers) {
      if (!isRasterLayer(layer) || nextRasters.has(layer.rasterAssetId)) continue;
      const asset = assets.find((item) => item.id === layer.rasterAssetId);
      if (!asset) continue;
      const previewBytes = await project.readAssetBytes(asset.id);
      if (generation !== loadGeneration) return;
      const decoded = await decodeRasterBytes(previewBytes, asset.mime_type, generation);
      if (generation !== loadGeneration) return;
      if (decoded) nextRasters.set(asset.id, decoded);
    }
    rasterAssets = nextRasters;
    await refreshFeatureLinks();
    if (generation !== loadGeneration) return;
    const ordered = [...layers].sort((left, right) => right.order - left.order || left.id.localeCompare(right.id));
    activeLayerId = ordered.some((layer) => layer.id === activeLayerId)
      ? activeLayerId
      : (!physicalMap && ordered.find(layerAcceptsEdits)?.id) || ordered[0]?.id || null;
    tool = "static";
    selectedFeature = null;
    applyEditorEvent({ type: "loaded" });
    recoveryPath = "";
    notice = "";
    studioOpen = studioSupported && !picking;
    if (physicalMap && !studioOpen) {
      epochBusy = true;
      if (!(await preparePhysicalEditor(generation))) return;
    }
    await tick();
    if (generation !== loadGeneration) return;
    const location = physicalMap && !studioOpen ? session.takePreviewLocation(mapId) : null;
    if (location && !focusLinkId && !focusFeatureId) {
      physicalSpot = location;
      defaultView = { center: location, zoom: Math.max(4, defaultView.zoom), rotation: 0 };
    }
    if (!studioOpen) mountEditor();
  } catch (cause) {
    if (generation !== loadGeneration) return;
    loadFailed = true;
    applyEditorEvent({
      type: "save-failed",
      message: cause instanceof Error ? cause.message : String(cause),
    });
    publish("error", { message: editorState.diagnostic });
  } finally {
    if (generation === loadGeneration) {
      busy = false;
      epochBusy = false;
      epochPhase = "";
      epochProgress = null;
    }
  }
}

async function reloadSavedMap() {
  const generation = loadGeneration;
  const confirmed = await confirmDialog({
    title: "Replace this draft with the saved map?",
    message: "Reloading discards your local edits and unfinished work. Export the draft first to keep a recovery copy.",
    confirmLabel: "Discard and reload",
    danger: true,
  });
  if (confirmed && generation === loadGeneration && conflict && !busy) {
    // A failed reload must never pair the old draft with the new revisions.
    studioView = studioApi?.capture() ?? studioView;
    studioApi = null;
    studioOpen = false;
    destroyEditor();
    closeLinkPanel();
    clearLandmassSelection();
    cancelGeometryPreview();
    commandStack = null;
    frame?.committed();
    canUndo = canRedo = false;
    applyEditorEvent({ type: "reload" });
    await load();
  }
}

async function toggleExport() {
  if (atlasOpen) {
    atlasOpen = false;
    return;
  }
  if (busy || epochBusy || epochPending || loadFailed || picking) return;
  const generation = loadGeneration;
  if (studioOpen && studioApi?.pendingTask()) return;
  if (!studioOpen && physicalTask() && !(await finishPhysicalTool())) return;
  if (dirty) {
    const confirmed = await confirmDialog({
      title: "Save this map before exporting?",
      message: "Atlas prints saved map content. Save your edits to include them in the export preview.",
      confirmLabel: "Save and preview",
    });
    if (!confirmed || generation !== loadGeneration || !(await save())) return;
  }
  if (generation !== loadGeneration || dirty) return;
  studioExport = studioOpen ? (studioApi?.exportView() ?? null) : null;
  atlasOpen = true;
}

async function save(): Promise<boolean> {
  if (frame?.draft) {
    if (busy || sketch || physicalTask()) return false;
    editor?.flush();
    frame.preview(frame.draft.document);
    return frame.save();
  }
  if (!mapId || !sourceAsset || !mapField || !layersField || !commandStack || busy || loadFailed) return false;
  if (!dirty) {
    applyEditorEvent({ type: "save-succeeded" });
    return true;
  }
  const generation = ++saveGeneration;
  busy = true;
  applyEditorEvent({ type: "save-started" });
  try {
    editor?.flush();
    const document = commandStack.document;
    const snapshot = cloneCollection(document.collection);
    const bytes = collectionBytes(snapshot);
    const hash = await sha256Hex(bytes);
    const layersValue = encodeLayersField({
      ...document,
      collection: snapshot,
      layers: document.layers,
    });
    const applied = await project.applyMapEdit({
      mapEntityId: mapId,
      descriptor: document.descriptor,
      layers: layersValue,
      bytes,
      uploadContentHash: hash,
      expectedMapRevision: mapField.revision,
      expectedLayersRevision: layersField.revision,
      expectedSourceRevision: sourceAsset.revision,
      linkMutations: document.linkMutations ?? [],
      images: frame ? referencedImages(document, frame.images()) : undefined,
    });
    if (generation !== saveGeneration) return false;
    frame?.committed();
    mapField = applied.map;
    layersField = applied.layers;
    layersFieldRevision = applied.layers.revision;
    sourceAsset = applied.source;
    commandStack.setBaseline(
      createMapDocument({
        descriptor: applied.map.value,
        layers: ensurePhysicalLockedClimateLayers(parseVectorLayers(applied.layers.value)),
        collection: snapshot,
      }),
    );
    linkEdits = [];
    void refreshFeatureLinks();
    draft = renderedCollection(snapshot);
    loaded = cloneCollection(snapshot);
    layers = ensurePhysicalLockedClimateLayers(parseVectorLayers(applied.layers.value));
    canUndo = false;
    canRedo = false;
    recoveryPath = "";
    applyEditorEvent({ type: "save-succeeded" });
    return true;
  } catch (cause) {
    if (generation !== saveGeneration) return false;
    const text = cause instanceof Error ? cause.message : String(cause);
    const parsed = parseVectorDiagnostic(text);
    if (parsed.code === "asset.revision-conflict" || text.toLowerCase().includes("revision conflict")) {
      applyEditorEvent({ type: "save-conflict", message: text });
    } else {
      applyEditorEvent({ type: "save-failed", message: text });
    }
    return false;
  } finally {
    if (generation === saveGeneration) busy = false;
  }
}

async function exportDraft() {
  if (!mapId || !commandStack) return;
  try {
    const packageBytes = recoveryPackageBytes(buildRecoveryPackage(mapId, commandStack.document));
    recoveryPath = await project.mapsRecoveryExport(mapId, packageBytes);
    notice = $ui("Draft exported to {0}", recoveryPath);
  } catch (cause) {
    applyEditorEvent({ type: "save-failed", message: cause instanceof Error ? cause.message : String(cause) });
  }
}

function isDirty() {
  return editorState.dirty;
}

function syncSnapToEditor() {
  editor?.setSnapTargetLayerIds(snapTargetLayerIds);
  editor?.setSnapOptions({
    enabled: snapEnabled,
    vertex: snapVertex,
    edge: snapEdge,
    intersection: snapIntersection,
  });
}

function toggleSnapEnabled() {
  if (!commandStack) return;
  dispatchCommand(setSnapSettingsCommand(!snapEnabled, snapEnabled));
}

function toggleSketchSnap() {
  sketchSnapPaused = !sketchSnapPaused;
  editor?.pauseSketchSnap(sketchSnapPaused);
}

function toggleSnapTargetLayer(layerId: string) {
  const next = new Set(snapTargetLayerIds);
  if (next.has(layerId)) next.delete(layerId);
  else next.add(layerId);
  snapTargetLayerIds = next;
  syncSnapToEditor();
}

function cancelGeometryPreview() {
  geometryJob?.abort();
  geometryJob = null;
  geometryJobGeneration += 1;
  operationProgress = null;
  geometryPreview = null;
  operationNotice = "";
  paintLandmassPreview();
}

async function startGeometryOperation(operation: GeometryOperationKind) {
  if (!commandStack) return;
  const document = commandStack.document;
  const selectedIds = [...selectedFeatureIds];
  const generation = geometryJobGeneration + 1;
  geometryJob?.abort();
  const controller = new AbortController();
  geometryJob = controller;
  geometryJobGeneration = generation;
  geometryPreview = null;
  operationNotice = "";
  operationProgress = { completed: 0, total: 1, label: operationLabel(operation) };
  editor?.setGeometryPreview(null);
  const params =
    operation === "buffer"
      ? { bufferDistance: Number(bufferDistance) }
      : operation === "simplify"
        ? { simplifyTolerance: Number(simplifyTolerance) }
        : {};
  const { buildPreviewAsync } = await import("../editor/geometry-preview.ts");
  if (generation !== geometryJobGeneration) return;
  const built = await buildPreviewAsync(document, operation, selectedIds, params, {
    signal: controller.signal,
    onProgress(progress) {
      if (generation === geometryJobGeneration) operationProgress = progress;
    },
  });
  if (generation !== geometryJobGeneration || controller.signal.aborted) return;
  geometryJob = null;
  operationProgress = null;
  if (built.error) {
    if (built.error.code !== "geometry.cancelled") operationNotice = built.error.detail;
    paintLandmassPreview();
    return;
  }
  if (!built.preview) return;
  geometryPreview = built.preview;
  editor?.setGeometryPreview(built.preview.previewFeatures);
}

function commitGeometryPreview() {
  if (!geometryPreview || !commandStack) return;
  const removed = commandStack.document.collection.features.filter((feature) =>
    geometryPreview!.removedFeatureIds.includes(feature.id),
  );
  dispatchCommand(applyGeometryOperationCommand(removed, geometryPreview.previewFeatures, geometryPreview.label));
  const ids = commitSelectionIds(geometryPreview);
  cancelGeometryPreview();
  queueMicrotask(() => {
    if (!editor || !commandStack) return;
    editor.syncDocument(commandStack.document.collection, layers, runtimeLayerRasters());
    editor.selectFeatureIds(ids);
  });
}

function updateMeasureFromSelection() {
  if (!commandStack || selectedOpFeatures.length === 0) return;
  const units = unitsForCoordinateSpace(coordinateSpace);
  if (tool === "measure-length") {
    const total = selectedOpFeatures.reduce(
      (sum, feature) => sum + (measureFeature(feature, coordinateSpace).length ?? 0),
      0,
    );
    measureReadout = formatMeasurement(total, units.length);
    return;
  }
  if (tool === "measure-area") {
    const total = selectedOpFeatures.reduce(
      (sum, feature) => sum + (measureFeature(feature, coordinateSpace).area ?? 0),
      0,
    );
    measureReadout = formatMeasurement(total, units.area);
  }
}

function applyCanvasMode(next = tool) {
  // Replacing the OpenLayers Draw interaction would discard the current sketch.
  if (sketch && next === tool) return;
  const paused = picking || linkArming || linkPanelOpen || spacePanning || (!canDraw && drawingTools.has(next));
  editor?.setMode(paused ? "static" : next);
}

function setTool(next: VectorDrawMode) {
  if (!canDraw && drawingTools.has(next)) return;
  if (sketch) return;
  overlaps = [];
  if (!physicalMap && drawingTools.has(next)) {
    editor?.clearSelection();
    lastDrawTool = null;
  }
  cancelGeometryPreview();
  if (next !== "landmass") clearLandmassHover();
  tool = next;
  measureReadout = "";
  editor?.clearMeasure();
  applyCanvasMode(next);
  if (next === "measure-length" || next === "measure-area") updateMeasureFromSelection();
}

function beginSpacePan(event: KeyboardEvent) {
  event.preventDefault();
  if (event.repeat || spacePanning) return;
  spacePanning = true;
  applyCanvasMode();
}

function endSpacePan() {
  if (!spacePanning) return;
  spacePanning = false;
  applyCanvasMode();
}

function switchLayer(layerId: string) {
  if (layerId === activeLayerId) return;
  editor?.switchLayer(layerId);
  activeLayerId = layerId;
  const layer = layers.find((item) => item.id === layerId);
  if (!layerAcceptsEdits(layer) || tool === "edit-points") setTool("static");
  else applyCanvasMode();
}

function createOverlayLayer(name?: string): string | null {
  if (!commandStack || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS) return null;
  const desired = name?.trim() ?? "";
  const family = overlayFamilyFromName(desired);
  const built = buildCreateOverlayLayer(
    commandStack.document,
    uniqueOverlayLayerName(layers, desired),
    family,
    overlayFamilyStyle(family),
  );
  dispatchCommand(built.command);
  switchLayer(built.layer.id);
  overlayCreateName = "";
  creatingOverlay = false;
  return built.layer.id;
}

function activeOccupiedGeometries() {
  const layerId = overlayAuthoring?.activeLayerId;
  if (!layerId) return [];
  return occupiedGeometries(overlayFeatures.filter((feature) => feature.properties.daena.layerId === layerId));
}

function displayLandmass(selection: LandmassSelection) {
  const geometry = displayLandmassGeometry(selection, activeOccupiedGeometries(), includeOccupied);
  return geometry ? withGeometry(selection, geometry) : null;
}

function paintLandmassPreview() {
  if (geometryPreview) return;
  const features = [];
  if (landmassHover && !hoverIsRedundant(landmassHover, landmassSelection)) {
    const hover = displayLandmass(landmassHover);
    if (hover) features.push(hoverPreviewFeature(hover));
  }
  if (landmassSelection) {
    const selected = displayLandmass(landmassSelection);
    if (selected) features.push(previewFeature(selected));
  }
  editor?.setGeometryPreview(features.length ? features : null);
}

function clearLandmassHover() {
  landmassHoverRequest += 1;
  if (landmassHoverTimer) {
    clearTimeout(landmassHoverTimer);
    landmassHoverTimer = undefined;
  }
  if (!landmassHover) return;
  landmassHover = null;
  paintLandmassPreview();
}

function scheduleLandmassHover(longitude: number, latitude: number) {
  if (tool !== "landmass" || landmassBusy) return;
  if (hoverCoversPoint(landmassHover, longitude, latitude)) return;
  if (hoverCoversPoint(landmassSelection, longitude, latitude)) {
    clearLandmassHover();
    return;
  }
  if (landmassHoverTimer) clearTimeout(landmassHoverTimer);
  landmassHoverTimer = setTimeout(() => void hoverLandmassAt(longitude, latitude), LANDMASS_HOVER_DELAY_MS);
}

async function hoverLandmassAt(longitude: number, latitude: number) {
  const epoch = appliedEpochOffsetYears;
  const currentMap = mapId;
  const generation = landmassWorldKey;
  if (!currentMap || tool !== "landmass" || landmassBusy) return;
  if (hoverCoversPoint(landmassHover, longitude, latitude)) return;
  const request = ++landmassHoverRequest;
  try {
    const proposal = await project.physicalProposeRegion(
      currentMap,
      epoch,
      Math.round(longitude * 1_000_000),
      Math.round(latitude * 1_000_000),
      "landmass",
    );
    if (
      request !== landmassHoverRequest ||
      tool !== "landmass" ||
      appliedEpochOffsetYears !== epoch ||
      mapId !== currentMap ||
      landmassWorldKey !== generation
    ) {
      return;
    }
    const next = selectionFromProposal(proposal, epoch);
    landmassHover = hoverIsRedundant(next, landmassSelection) ? null : next;
    paintLandmassPreview();
  } catch {
    if (request !== landmassHoverRequest) return;
    clearLandmassHover();
  }
}

function clearLandmassSelection(hint = "") {
  landmassRequest += 1;
  landmassBusy = false;
  landmassSelection = null;
  landGeometryCache = null;
  landmassHint = hint;
  clearLandmassHover();
  paintLandmassPreview();
}

function commitLandmassToLayer(layerId: string, subtractOccupied = false) {
  const selection = landmassSelection;
  if (!selection) return;
  const prepared = subtractOccupied
    ? selectionMinusOccupied(selection, activeOccupiedGeometries(), includeOccupied)
    : { ok: true as const, selection };
  if (!prepared.ok) {
    landmassHint = prepared.detail;
    return;
  }
  addOverlayFeature(featureFromSelection(prepared.selection, layerId));
  landmassHint = $ui("{0} added. Set its color, then save.", selection.label);
  landmassSelection = null;
  clearLandmassHover();
  paintLandmassPreview();
  setTool("select");
}

function createFromLandmassSelection() {
  if (!landmassSelection) return;
  const layerId = createOverlayLayer(overlayCreateName);
  if (!layerId) {
    landmassHint = $ui("Could not create overlay.");
    return;
  }
  commitLandmassToLayer(layerId);
}

function addFromLandmassSelection() {
  const layer = overlayLayers.find((item) => item.id === overlayAuthoring?.activeLayerId);
  if (!layer || layer.locked || !layer.defaultVisible) {
    landmassHint = $ui("Create or select an unlocked overlay first.");
    return;
  }
  commitLandmassToLayer(layer.id, true);
}

async function invertLandmassSelection() {
  const selection = landmassSelection;
  const epoch = appliedEpochOffsetYears;
  const generation = landmassWorldKey;
  const currentMap = mapId;
  if (!selection || !currentMap || landmassBusy) return;
  const request = ++landmassRequest;
  landmassBusy = true;
  landmassHint = $ui("Inverting selection…");
  try {
    let land =
      landGeometryCache?.mapId === currentMap &&
      landGeometryCache.epoch === epoch &&
      landGeometryCache.generation === generation
        ? landGeometryCache.proposal
        : null;
    if (!land) {
      land = await project.physicalProposeRegion(currentMap, epoch, 0, 0, "land");
      if (
        request !== landmassRequest ||
        appliedEpochOffsetYears !== epoch ||
        mapId !== currentMap ||
        landmassWorldKey !== generation
      ) {
        return;
      }
      landGeometryCache = { mapId: currentMap, epoch, generation, proposal: land };
    }
    if (request !== landmassRequest) return;
    const next = invertSelection(selection, land);
    if (!next.ok) {
      landmassHint = next.detail;
      return;
    }
    landmassSelection = next.selection;
    landmassHint = next.selection ? $ui("Selection inverted over all land.") : $ui("Selection cleared.");
    paintLandmassPreview();
  } catch (cause) {
    if (request !== landmassRequest) return;
    landmassHint = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (request === landmassRequest) landmassBusy = false;
  }
}

async function selectLandmassAt(longitude: number, latitude: number, mode: "replace" | "add" | "subtract") {
  const epoch = appliedEpochOffsetYears;
  const currentMap = mapId;
  const generation = landmassWorldKey;
  if (!currentMap || landmassBusy) return;
  const request = ++landmassRequest;
  landmassBusy = true;
  landmassHint = $ui("Selecting landmass…");
  try {
    const proposal = await project.physicalProposeRegion(
      currentMap,
      epoch,
      Math.round(longitude * 1_000_000),
      Math.round(latitude * 1_000_000),
      "landmass",
    );
    if (
      request !== landmassRequest ||
      appliedEpochOffsetYears !== epoch ||
      mapId !== currentMap ||
      landmassWorldKey !== generation
    ) {
      return;
    }
    const next = combineSelection(landmassSelection, proposal, epoch, mode);
    if (!next.ok) {
      landmassHint = next.detail;
      return;
    }
    landmassSelection = next.selection;
    landmassHint = next.selection ? $ui("Landmass selected. Shift-click adds, Alt-click subtracts.") : $ui("Selection cleared.");
    paintLandmassPreview();
  } catch (cause) {
    if (request !== landmassRequest) return;
    landmassHint = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (request === landmassRequest) landmassBusy = false;
  }
}

function setOverlayActiveLayer(id: string) {
  if (!overlayLayers.some((layer) => layer.id === id)) return;
  activeLayerId = id;
}

function renameOverlayLayer(id: string, name: string) {
  const layer = overlayLayers.find((item) => item.id === id);
  if (!layer || !commandStack) return;
  const trimmed = name.trim();
  if (!trimmed || trimmed === layer.name) return;
  dispatchCommand(renameLayerCommand(layer.id, trimmed, layer.name));
}

function deleteOverlayLayer(id: string) {
  const layer = overlayLayers.find((item) => item.id === id);
  if (!layer || !commandStack || layer.locked) return;
  const removedFeatures = commandStack.document.collection.features.filter(
    (feature) => featureLayerId(feature) === layer.id,
  );
  dispatchCommand(deleteLayerCommand(layer.id, layer, removedFeatures));
  if (activeLayerId === id) {
    activeLayerId = overlayLayers.find((item) => item.id !== id)?.id ?? listedLayers[0]?.id ?? null;
  }
}

function setOverlayVisible(id: string, visible: boolean) {
  const layer = overlayLayers.find((item) => item.id === id);
  if (!layer || !commandStack) return;
  dispatchCommand(setLayerVisibilityCommand(layer.id, visible, layer.defaultVisible));
}

function updateOverlayLayerStyle(id: string, patch: Partial<VectorLayerDefinition["style"]>) {
  const layer = overlayLayers.find((item) => item.id === id);
  if (!layer) return;
  updateStyle(layer, patch);
}

function setOverlayOpacity(id: string, opacity: number) {
  const layer = overlayLayers.find((item) => item.id === id);
  if (!layer) return;
  setLayerOpacity(layer, opacity);
}

function addOverlayFeature(feature: VectorFeature) {
  dispatchCommand(
    createFeatureCommand({
      ...feature,
      geometry: wrapGeographicGeometry(feature.geometry),
    }),
  );
}

function updateOverlayFeatureStyle(id: string, patch: Partial<VectorLayerDefinition["style"]>) {
  if (!commandStack) return;
  const feature = commandStack.document.collection.features.find((item) => item.id === id);
  if (!feature) return;
  const previous = selectedMetadataSnapshot(feature);
  const next = { ...previous, style: { ...(feature.properties.daena.style ?? {}), ...patch } };
  dispatchCommand(
    setFeaturesMetadataByIdCommand(
      { [id]: next },
      { [id]: previous },
      "Edit region style",
      `overlay-style:${id}:${Object.keys(patch).join(",")}`,
    ),
  );
}

function renameOverlayFeature(id: string, name: string | null) {
  if (!commandStack) return;
  const feature = commandStack.document.collection.features.find((item) => item.id === id);
  if (!feature) return;
  const previous = featureName(feature);
  if (previous === name) return;
  dispatchCommand(setFeatureMetadataCommand(id, name, previous));
}

function deleteOverlayFeatures(ids: string[]) {
  if (!commandStack) return;
  const command = captureDeleteFeatures(commandStack.document, ids);
  if (!command) return;
  dispatchCommand(command);
}

function addLayer() {
  if (!commandStack || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS) return;
  const built = buildCreateLayer(commandStack.document, $ui("Layer {0}", layers.filter(isVectorLayer).length + 1));
  dispatchCommand(built.command);
  switchLayer(built.layer.id);
  setTool(physicalMap ? "select" : "polygon");
}

async function addRasterLayer() {
  if (!mapId || !commandStack || physicalMap) return;
  if (rasterLayerCount >= IMAGE_MAX_RASTER_LAYERS) {
    notice = $ui("Raster layer count exceeds the budget of {0}.", IMAGE_MAX_RASTER_LAYERS);
    return;
  }
  const source = await project.pickImageMapFile();
  if (typeof source !== "string") return;
  if (!source.toLowerCase().endsWith(".png")) {
    notice = $ui("Raster layers require a PNG asset. Use Rasters for JPEG or SVG overlays.");
    return;
  }
  try {
    busy = true;
    const attached = await project.attachMapRasterAsset(mapId, source);
    if (attached.asset.mime_type !== "image/png") {
      notice = $ui("Raster layers require a PNG asset.");
      return;
    }
    await rememberRasterAsset(attached.asset.id, attached.asset.mime_type);
    const built = buildCreateRasterLayer(
      commandStack.document,
      attached.asset.filename.replace(/\.[^.]+$/, "") || "Raster layer",
      attached.asset.id,
    );
    dispatchCommand(built.command);
    switchLayer(built.layer.id);
  } catch (cause) {
    applyEditorEvent({ type: "save-failed", message: cause instanceof Error ? cause.message : String(cause) });
  } finally {
    busy = false;
  }
}

async function duplicateLayer(layer: MapLayerDefinition) {
  if (!commandStack || (physicalMap && immutablePhysicalLayerIds.has(layer.id))) return;
  if (isVectorLayer(layer) && layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS) return;
  if (isRasterLayer(layer) && rasterLayerCount >= IMAGE_MAX_RASTER_LAYERS) return;
  if (isRasterLayer(layer)) {
    if (!mapId) return;
    try {
      busy = true;
      const attached = await project.duplicateMapRasterAsset(mapId, layer.rasterAssetId);
      await rememberRasterAsset(attached.asset.id, attached.asset.mime_type);
      const built = buildDuplicateLayer(commandStack.document, layer, attached.asset.id);
      if (!built) return;
      dispatchCommand(built.command);
      switchLayer(built.layer.id);
    } catch (cause) {
      applyEditorEvent({ type: "save-failed", message: cause instanceof Error ? cause.message : String(cause) });
    } finally {
      busy = false;
    }
    return;
  }
  const built = buildDuplicateLayer(commandStack.document, layer);
  if (!built) return;
  dispatchCommand(built.command);
  switchLayer(built.layer.id);
}

function toggleVisible(layer: MapLayerDefinition) {
  const nextVisible = !layer.defaultVisible;
  if (!commandStack) return;
  dispatchCommand(setLayerVisibilityCommand(layer.id, nextVisible, layer.defaultVisible));
  if (!physicalMap && !nextVisible && layer.id === activeLayerId) setTool("static");
}

function openDetachDialog(layer: MapLayerDefinition) {
  if (!physicalMap || !isVectorLayer(layer) || !isPhysicalDerivedLayerId(layer.id)) return;
  if (physicalFeaturesForLayer(derivedPhysical, layer.id).length === 0) return;
  detachLayerId = layer.id;
  detachError = "";
}

async function confirmDetach(scope: PhysicalDetachScope) {
  if (!commandStack || !detachLayer || !isPhysicalDerivedLayerId(detachLayer.id)) return;
  const plan = buildPhysicalDetachPlan({
    collection: derivedPhysical,
    document: commandStack.document,
    sourceLayer: detachLayer,
    epochOffsetYears: appliedEpochOffsetYears,
    scope,
    selectedIds: selectedFeatureIds,
  });
  if ("code" in plan) {
    detachError = plan.message;
    return;
  }
  dispatchCommand(
    detachPhysicalFeaturesCommand({
      sourceLayerId: plan.sourceLayerId,
      sourceLayerName: plan.sourceLayerName,
      sourceWasVisible: detachLayer.defaultVisible,
      targetLayer: plan.targetLayer,
      copies: plan.copies,
    }),
  );
  detachLayerId = null;
  activeLayerId = plan.targetLayer.id;
  editor?.switchLayer(plan.targetLayer.id);
  setTool("select");
  await tick();
  editor?.selectFeatureIds(plan.copies.map((feature) => feature.id));
  notice = $ui(
    plan.copies.length === 1
      ? "Detached {0} feature from {1} at {2}. Save to commit the snapshot."
      : "Detached {0} features from {1} at {2}. Save to commit the snapshot.",
    plan.copies.length,
    plan.sourceLayerName,
    formatEpoch(plan.epochOffsetYears),
  );
}

function toggleLock(layer: MapLayerDefinition) {
  if (physicalMap && immutablePhysicalLayerIds.has(layer.id)) return;
  if (!commandStack) return;
  const nextLocked = !layer.locked;
  if (!nextLocked && snapTargetLayerIds.has(layer.id)) toggleSnapTargetLayer(layer.id);
  dispatchCommand(setLayerLockedCommand(layer.id, nextLocked, layer.locked));
  if (layer.id === activeLayerId) {
    if (nextLocked || !isVectorLayer(layer)) setTool("static");
    else applyCanvasMode();
  }
}

function renameLayer(layer: MapLayerDefinition, name: string) {
  if (physicalMap && immutablePhysicalLayerIds.has(layer.id)) return;
  const trimmed = name.trim();
  renamingId = null;
  if (!trimmed || trimmed === layer.name || !commandStack) return;
  dispatchCommand(renameLayerCommand(layer.id, trimmed, layer.name));
}

function focusOnMount(node: HTMLInputElement) {
  node.focus();
}

function moveLayer(layer: MapLayerDefinition, direction: -1 | 1) {
  if ((physicalMap && immutablePhysicalLayerIds.has(layer.id)) || !commandStack) return;
  const book = isOverlayLayer(layer) ? overlayLayers : physicalBookLayers;
  const index = book.findIndex((item) => item.id === layer.id);
  const neighbor = book[index + direction];
  if (!neighbor) return;
  dispatchCommand(reorderLayerCommand(layer.id, neighbor.order, layer.order, neighbor.id, layer.order, neighbor.order));
}

function dropLayer(sourceId: string, targetId: string) {
  if (!commandStack || sourceId === targetId) return;
  const nextIds = reorderLayerBookIds(layers, sourceId, targetId);
  if (!nextIds) return;
  const previousIds = [...layers]
    .sort((left, right) => left.order - right.order || left.id.localeCompare(right.id))
    .map((item) => item.id);
  dispatchCommand(reorderLayersByIdsCommand(nextIds, previousIds));
}

function onLayerKey(event: KeyboardEvent, layer: MapLayerDefinition) {
  if (!event.altKey) return;
  if (event.key === "ArrowUp") {
    event.preventDefault();
    moveLayer(layer, -1);
  } else if (event.key === "ArrowDown") {
    event.preventDefault();
    moveLayer(layer, 1);
  }
}

function updateStyle(layer: MapLayerDefinition, patch: Partial<VectorLayerDefinition["style"]>) {
  if ((physicalMap && immutablePhysicalLayerIds.has(layer.id)) || !commandStack || !isVectorLayer(layer)) return;
  const style = { ...layer.style, ...patch };
  dispatchCommand(setLayerStyleCommand(layer.id, style, { ...layer.style }));
}

function setLayerOpacity(layer: MapLayerDefinition, opacity: number) {
  if ((physicalMap && immutablePhysicalLayerIds.has(layer.id)) || !commandStack) return;
  dispatchCommand(setLayerOpacityCommand(layer.id, opacity, layer.opacity));
}

function removeLayer(layer: MapLayerDefinition) {
  if ((physicalMap && immutablePhysicalLayerIds.has(layer.id)) || !commandStack || layer.locked) return;
  const savedCount = featureCountForLayer(loaded, layer.id);
  const draftCount = featureCountForLayer(draft, layer.id);
  const raster = isRasterLayer(layer);
  let warning = raster
    ? $ui("Delete raster layer {0}? The raster asset stays in the project.", layer.name)
    : $ui(
        savedCount === 1
          ? "Delete {0}? This removes {1} saved feature from the map."
          : "Delete {0}? This removes {1} saved features from the map.",
        layer.name,
        savedCount,
      );
  if (!raster && draftCount !== savedCount) {
    warning += " " + $ui("Unsaved draft features on this layer ({0}) will be discarded.", draftCount);
  }
  if (!confirm(warning)) return;
  const removedFeatures = commandStack.document.collection.features.filter(
    (feature) => featureLayerId(feature) === layer.id,
  );
  dispatchCommand(deleteLayerCommand(layer.id, layer, removedFeatures));
  if (!physicalMap) {
    applyCanvasMode();
    return;
  }
  const remaining = [...layers].sort((left, right) => right.order - left.order || left.id.localeCompare(right.id));
  activeLayerId = remaining[0]?.id ?? null;
  if (activeLayerId) editor?.switchLayer(activeLayerId);
}

async function rememberRasterAsset(assetId: string, mimeType: string) {
  const bytes = await project.readAssetBytes(assetId);
  const decoded = await decodeRasterBytes(bytes, mimeType, loadGeneration);
  if (!decoded) return;
  const next = new Map(rasterAssets);
  next.set(assetId, decoded);
  rasterAssets = next;
}

function backgroundExtentForRaster(width: number, height: number): [number, number, number, number] {
  if (coordinateSpace.kind === "image") return extentOf(coordinateSpace);
  if (coordinateSpace.kind === "world" || coordinateSpace.kind === "geographic") return extentOf(coordinateSpace);
  return [0, 0, width, height];
}

async function addRaster() {
  if (!mapId || !commandStack || physicalMap) return;
  if (listedRasters.length >= IMAGE_MAX_RASTER_LAYERS) {
    notice = $ui("Raster count exceeds the budget of {0}.", IMAGE_MAX_RASTER_LAYERS);
    return;
  }
  const source = await project.pickImageMapFile();
  if (typeof source !== "string") return;
  try {
    busy = true;
    const attached = await project.attachMapRasterAsset(mapId, source);
    await rememberRasterAsset(attached.asset.id, attached.asset.mime_type);
    const background: MapBackgroundRef = {
      id: crypto.randomUUID(),
      assetId: attached.asset.id,
      name: attached.asset.filename.replace(/\.[^.]+$/, "") || "Raster",
      visible: true,
      locked: false,
      opacity: 1,
      order: nextBackgroundOrder(listedRasters),
      extent: backgroundExtentForRaster(attached.width, attached.height),
    };
    dispatchCommand(addBackgroundCommand(background));
  } catch (cause) {
    applyEditorEvent({ type: "save-failed", message: cause instanceof Error ? cause.message : String(cause) });
  } finally {
    busy = false;
  }
}

async function replaceRaster(current: MapBackgroundRef) {
  if (!mapId || !commandStack || physicalMap) return;
  const source = await project.pickImageMapFile();
  if (typeof source !== "string") return;
  try {
    busy = true;
    const attached = await project.attachMapRasterAsset(mapId, source);
    await rememberRasterAsset(attached.asset.id, attached.asset.mime_type);
    dispatchCommand(
      replaceBackgroundCommand(
        current.id,
        {
          ...current,
          assetId: attached.asset.id,
          name: attached.asset.filename.replace(/\.[^.]+$/, "") || current.name,
          extent: backgroundExtentForRaster(attached.width, attached.height),
        },
        current,
      ),
    );
  } catch (cause) {
    applyEditorEvent({ type: "save-failed", message: cause instanceof Error ? cause.message : String(cause) });
  } finally {
    busy = false;
  }
}

function removeRaster(current: MapBackgroundRef) {
  if (!commandStack) return;
  if (!confirm($ui("Remove {0}? The raster overlay is removed from this map.", current.name))) return;
  dispatchCommand(removeBackgroundCommand(current.id, current));
}

function moveRaster(current: MapBackgroundRef, direction: -1 | 1) {
  if (!commandStack) return;
  const index = listedRasters.findIndex((item) => item.id === current.id);
  const neighbor = listedRasters[index + direction];
  if (!neighbor) return;
  dispatchCommand(
    reorderBackgroundCommand(current.id, neighbor.order, current.order, neighbor.id, current.order, neighbor.order),
  );
}

function applyCalibration() {
  if (!commandStack) return;
  const metres = calibrateMetres ?? null;
  if (metres !== null && (!Number.isFinite(metres) || metres <= 0)) {
    notice = $ui("Calibration requires a positive metres-per-unit value, or leave it empty for arbitrary units.");
    return;
  }
  const command =
    coordinateSpace.kind === "image"
      ? calibrateImageToWorld(commandStack.document, metres)
      : calibrateWorldUnits(commandStack.document, metres);
  if (!command) {
    notice = $ui("Geographic maps are not calibrated this way.");
    return;
  }
  notice = "";
  dispatchCommand(command);
}

// Each navigation is consumed once. Refreshing pins, editing or changing views must
// not return the camera to an old request.
let lastTarget = "";
$effect(() => {
  const link = focusLinkId;
  const feature = focusFeatureId;
  const key = link ? "link:" + link : feature ? "feature:" + feature : "";
  if (!key) {
    lastTarget = "";
    return;
  }
  if (
    key === lastTarget ||
    picking ||
    busy ||
    loadFailed ||
    (link && (!pinsReady || pinsFailed)) ||
    !(studioOpen ? studioApi : editor)
  )
    return;
  lastTarget = key;
  untrack(() => {
    const api = studioOpen ? studioApi : null;
    const generation = loadGeneration;
    void (api ? api.finishTool() : finishPhysicalTool()).then((ready) => {
      if (ready && api === studioApi && lastTarget === key && generation === loadGeneration)
        navigateToTarget(link, feature);
    });
  });
});

$effect(() => {
  picking;
  if (editor) untrack(() => applyCanvasMode());
});

$effect(() => {
  appliedEpochOffsetYears;
  untrack(() => {
    if (landmassHover) clearLandmassHover();
    if (landmassSelection && landmassSelection.epochOffsetYears !== appliedEpochOffsetYears) {
      clearLandmassSelection("Landmass selection cleared because the epoch changed.");
    }
  });
});

$effect(() => {
  mapId;
  landmassWorldKey;
  untrack(() => {
    if (landmassSelection || landGeometryCache || landmassHover) {
      clearLandmassSelection("Landmass selection cleared because the map changed.");
    }
  });
});

$effect(() => {
  includeOccupied;
  overlayAuthoring?.activeLayerId;
  overlayFeatures;
  untrack(() => paintLandmassPreview());
});

function onKey(event: KeyboardEvent) {
  if (!focused || event.defaultPrevented || dialogState.open || atlasOpen || busy) return;
  const target = event.target instanceof HTMLElement ? event.target : null;
  if (event.isComposing || target?.closest("input, textarea, select, [contenteditable=true]")) return;
  if (sketch) {
    const shortcut = event.metaKey || event.ctrlKey;
    if (event.code === "Space" && !target?.closest("button")) beginSpacePan(event);
    else if (event.key === "Escape") editor?.cancelSketch();
    else if (event.key === "\\" && snapEnabled && !event.repeat) toggleSketchSnap();
    else if (event.key === "Backspace" || (shortcut && !event.shiftKey && event.key.toLowerCase() === "z"))
      editor?.undoPoint();
    else if (event.key === "Enter" && !target?.closest("button")) editor?.finishSketch();
    else if (!(shortcut && event.key.toLowerCase() === "s")) return;
    event.preventDefault();
    return;
  }
  if (tool === "edit-points") {
    if (event.key === "Escape") {
      event.preventDefault();
      if (!editor?.cancelVertexDrag()) setTool("select");
      return;
    }
    // A vertex edit must never turn into deletion of the entire shape.
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      if (vertex?.removable && !event.repeat) editor?.removeVertex();
      return;
    }
  }
  if (picking && event.key === "Escape") {
    event.preventDefault();
    oncancelpick?.();
    return;
  }
  if (studioOpen) {
    // Studio handles its own map and sidebar shortcuts.
    if (event.key === "Escape" && fullscreen && !event.isComposing) void setFullscreen(false);
    return;
  }
  if (event.key === "Escape" && (landmassSelection || tool === "landmass")) {
    event.preventDefault();
    if (landmassSelection) clearLandmassSelection();
    else setTool("select");
    return;
  }
  if (event.key === "Escape" && linkPanelOpen) {
    event.preventDefault();
    closeLinkPanel();
    linkTool?.focus();
    return;
  }
  if (event.key === "Escape" && fullscreen) {
    event.preventDefault();
    void setFullscreen(false);
    return;
  }
  if (event.key === "Escape" && (geometryPreview || operationProgress || geometryJob)) {
    event.preventDefault();
    cancelGeometryPreview();
    return;
  }
  if (event.key === "Escape" && tool === "trace") {
    event.preventDefault();
    setTool("static");
    return;
  }
  if (event.key === "Escape" && measureReadout) {
    event.preventDefault();
    measureReadout = "";
    editor?.clearMeasure();
    if (tool.startsWith("measure-")) setTool("static");
    return;
  }
  if (event.key === "Escape" && selectedFeatureIds.length > 0) {
    event.preventDefault();
    editor?.clearSelection();
    selectedFeature = null;
    selectedFeatureIds = [];
    return;
  }
  if (event.key === "Escape" && frame) {
    event.preventDefault();
    void requestBack();
    return;
  }
  const meta = event.metaKey || event.ctrlKey;
  if (!meta && event.code === "Space") {
    if (
      studioOpen ||
      (event.target instanceof HTMLElement && event.target.closest("button, a, summary, [role='button']"))
    ) {
      return;
    }
    beginSpacePan(event);
    return;
  }
  if (meta && event.key.toLowerCase() === "s") {
    event.preventDefault();
    void save();
  } else if (meta && event.key.toLowerCase() === "z") {
    event.preventDefault();
    if (event.shiftKey) redoEdit();
    else undoEdit();
  } else if (meta && event.key.toLowerCase() === "c") {
    event.preventDefault();
    copySelectedFeatures();
  } else if (meta && event.key.toLowerCase() === "v") {
    event.preventDefault();
    void pasteFeatures();
  } else if (meta && event.key.toLowerCase() === "d") {
    event.preventDefault();
    duplicateSelectedFeatures();
  } else if (meta && event.key.toLowerCase() === "a") {
    event.preventDefault();
    selectAllFeatures();
  } else if (!meta && !renamingId && !picking) {
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      deleteSelectedFeatures();
    } else if (event.key === "v") setTool("select");
    else if (event.key === "h") setTool("static");
    if (event.key === "t") setTool("trace");
    if (event.key === "p") setTool("point");
    if (event.key === "l") setTool("linestring");
    if (event.key === "g") setTool("polygon");
    if (event.key === "r") setTool("rectangle");
    if (event.key === "f") setTool("freehand");
    if (event.key === "\\") toggleSnapEnabled();
    if (event.key === "d") setTool("measure-distance");
    if (event.key === "M") setTool("measure-length");
    if (event.key === "A") setTool("measure-area");
  }
}

onMount(() => {
  if (!mapId) return;
  let mounted = true;
  let unlistenHistoricalProgress: (() => void) | null = null;
  const handleLayerMenuOutside = (event: MouseEvent) => {
    const target = event.target as HTMLElement | null;
    if (!target?.closest(".layer-card") && !target?.closest(".raster-card")) {
      openMenuLayerId = null;
      openCustomizeLayerId = null;
      openRasterMenuId = null;
    }
  };
  window.addEventListener("click", handleLayerMenuOutside);
  const unregister = session.registerNativeVectorSession({
    save: async () => {
      await save();
    },
    isDirty,
    saving: () => busy,
    refreshPins: async () => {
      repairLink = null;
      navigationNotice = "";
      await refreshFeatureLinks();
    },
    preparePick: () => (studioOpen ? setStudioOpen(false) : finishPhysicalTool()),
    pendingTask: () => (studioOpen ? (studioApi?.pendingTask() ?? null) : physicalTask()),
    teardown: () => editor?.dispose(),
  });
  window.addEventListener("keydown", onKey);
  const onKeyUp = (event: KeyboardEvent) => {
    if (event.code === "Space") endSpacePan();
  };
  window.addEventListener("keyup", onKeyUp);
  window.addEventListener("blur", endSpacePan);
  void listen<PhysicalHistoricalProgress>(PHYSICAL_HISTORICAL_PROGRESS_EVENT, (event) => {
    handleHistoricalProgress(event.payload);
  })
    .then((unlisten) => {
      if (!mounted) {
        unlisten();
        return;
      }
      unlistenHistoricalProgress = unlisten;
      void load();
    })
    .catch(() => {
      if (mounted) void load();
    });
  return () => {
    mounted = false;
    window.removeEventListener("keydown", onKey);
    window.removeEventListener("keyup", onKeyUp);
    window.removeEventListener("blur", endSpacePan);
    loadGeneration += 1;
    pinRequest += 1;
    saveGeneration += 1;
    unlistenHistoricalProgress?.();
    destroyEditor();
    epochRequest += 1;
    if (epochTimer) clearTimeout(epochTimer);
    for (const url of objectUrls) URL.revokeObjectURL(url);
    objectUrls.length = 0;
    rasterAssets = new Map();
    window.removeEventListener("click", handleLayerMenuOutside);
    unregister();
  };
});
</script>

{#if !mapId}
  <NativeVectorImporter
    mode={start === "import" ? "image" : "geojson"}
    {oncreated}
    {oncancel}
    onfullscreen={(enabled) => void setFullscreen(enabled)}
    {fullscreen} />
{:else}
  <section
    class="native-vector-editor"
    bind:clientWidth={editorWidth}
    class:view-loading={mapViewLoading}
    aria-label={$ui("Native vector map editor")}>
    <WorkspaceTopbar
      backLabel={frame ? $ui("Back to canvas") : $ui("Back to workspace")}
      title={frame
        ? `${frame.canvasName} / ${mapName ?? $ui("Map")}`
        : studioOpen
          ? $ui("Atlas Studio")
          : physicalMap
            ? $ui("Physical world")
            : $ui("Vector map")}
      subtitle={frame?.draft
        ? $ui("New map · Save with canvas")
        : frame
          ? dirty
            ? $ui("Linked map · Unsaved changes")
            : $ui("Linked map · Edits update the original")
          : studioOpen && studioStage
            ? studioStage
            : physicalMap
              ? dirty
                ? $ui("Unsaved authored changes · {0}", unitsLabel)
                : $ui("Generated world map")
              : dirty
                ? $ui("Unsaved changes · {0}", unitsLabel)
                : unitsLabel}
      icon={brandIcon}
      onBack={() => void requestBack()}
      actionsLabel={physicalMap ? $ui("Physical map actions") : $ui("Vector drawing tools")}>
      <div class="header-actions" data-workspace-topbar-actions>
        {#if frame}
          {@render frame.navigation(busy || !!sketch)}
          <button
            type="button"
            class="quiet-button small focus-frame"
            aria-pressed={frame.focusMode}
            title={frame.focusMode ? $ui("Return to in-place editing") : $ui("Expand the active map to fill the editing area")}
            onclick={frame.toggleFocus}>
            {#if frame.focusMode}<PanelsTopLeft size={14} />{$ui("In place")}{:else}<Scan size={14} />{$ui("Focus")}{/if}
          </button>
          <button
            type="button"
            class="quiet-button small"
            disabled={busy || !!sketch || loadFailed}
            onclick={frame.importFile}>{$ui("Import file")}</button>
        {/if}
        {#if !physicalMap}
          <button
            type="button"
            class="icon-button"
            class:active={panelOpen}
            aria-label={$ui("Layers and properties")}
            aria-expanded={panelOpen}
            title={$ui("Layers and properties")}
            onclick={() => (showPanel = !panelOpen)}><Layers {...iconProps} /><span class="tool-label">{$ui("Layers")}</span></button>
        {/if}
        {#if physicalMap && studioSupported}
          <div class="map-mode-switch" role="group" aria-label={$ui("Map view")}>
            <button
              type="button"
              class:active={!studioOpen}
              aria-pressed={!studioOpen}
              disabled={busy || epochBusy || mountingPhysicalEditor}
              onclick={() => void setStudioOpen(false)}>{$ui("Physical map")}</button>
            <button
              type="button"
              class:active={studioOpen}
              aria-pressed={studioOpen}
              disabled={picking || mapViewLoading || loadFailed}
              title={picking ? $ui("Finish or cancel the location pick first") : $ui("Atlas Studio")}
              onclick={() => setStudioOpen(true)}>{$ui("Atlas Studio")}</button>
          </div>
        {/if}
        {#if !studioOpen}
          <button
            type="button"
            class="icon-button"
            class:active={linkArming || linkPanelOpen}
            aria-pressed={linkArming || linkPanelOpen}
            bind:this={linkTool}
            aria-label={$ui("Link location")}
            title={frame?.draft
              ? $ui("Save the canvas before linking")
              : linkArming
                ? $ui("Click map to choose a location")
                : $ui("Link location")}
            disabled={!!frame?.draft || !mapId || picking || !!sketch}
            onclick={() => requestLinkFromToolbar()}><Link2 {...iconProps} /><span class="link-label">{$ui("Link location")}</span></button>
        {/if}
        {#if !studioOpen}
          <button
            type="button"
            class="icon-button"
            aria-label={$ui("Add layer")}
            title={$ui("Add layer")}
            disabled={busy || !!sketch || layers.length >= VECTOR_MAX_LAYERS}
            onclick={() => addLayer()}><SquarePlus {...iconProps} /><span class="tool-label">{$ui("Add layer")}</span></button>
          <button
            type="button"
            class="icon-button save"
            aria-label={busy ? $ui("Saving…") : frame?.draft ? $ui("Save canvas and new maps") : dirty ? $ui("Save") : $ui("Saved")}
            title={busy ? $ui("Saving…") : frame?.draft ? $ui("Save canvas and new maps") : dirty ? $ui("Save") : $ui("Saved")}
            disabled={busy || !!sketch || (!frame?.draft && !dirty)}
            onclick={() => void save()}><Save {...iconProps} /><span class="tool-label">{$ui(busy ? "Saving…" : dirty || frame?.draft ? "Save" : "Saved")}</span></button>
        {/if}
        {#if studioOpen}
          <button
            type="button"
            class="icon-button"
            aria-label={$ui("Refresh Atlas")}
            title={$ui("Refresh Atlas")}
            onclick={() => studioApi?.refresh()}><RefreshCw {...iconProps} /></button>
          <button
            type="button"
            class="icon-button"
            aria-label={$ui("Regenerate cache")}
            title={$ui("Regenerate cache")}
            onclick={() => studioApi?.requestRegenerate()}><RotateCcw {...iconProps} /></button>
          <button
            type="button"
            class="icon-button"
            aria-label={$ui("Keyboard help")}
            title={$ui("Keyboard help")}
            onclick={() => studioApi?.toggleHelp()}><CircleHelp {...iconProps} /></button>
        {/if}
        {#if atlasSupported}
          <button
            type="button"
            class="icon-button"
            class:active={atlasOpen}
            aria-pressed={atlasOpen}
            aria-label={$ui("Export atlas")}
            title={picking || (studioOpen && studioApi?.pendingTask())
              ? $ui("Finish or cancel the current task before exporting")
              : dirty
                ? $ui("Save changes and preview export")
                : $ui("Export atlas")}
            disabled={busy ||
              !!sketch ||
              epochBusy ||
              epochPending ||
              loadFailed ||
              picking ||
              (studioOpen && !!studioApi?.pendingTask())}
            onclick={() => void toggleExport()}><Download {...iconProps} /></button>
        {/if}
        <button
          type="button"
          class="icon-button"
          class:active={fullscreen}
          aria-label={fullscreen ? $ui("Exit full screen") : $ui("Full screen")}
          aria-pressed={fullscreen}
          title={fullscreen ? $ui("Exit full screen (Esc)") : $ui("Full screen")}
          onclick={toggleFullscreen}
          >{#if fullscreen}<Minimize2 {...iconProps} />{:else}<Maximize2 {...iconProps} />{/if}</button>
      </div>
    </WorkspaceTopbar>
    {#if linkPanelOpen && mapId && !studioOpen}
      <MapLocationLinkPanel
        docked
        inert={atlasOpen || busy || loadFailed}
        {mapId}
        bind:anchor={linkAnchor}
        arming={linkArming}
        onclose={() => {
          closeLinkPanel();
          linkTool?.focus();
        }}
        onresnap={() => {
          linkArming = true;
          editor?.setMode("static");
        }}
        {linkEdits}
        {changeLocation}
        onlinked={() => (linkCompleted = true)}
        {onopen} />
    {/if}
    {#if conflict}
      <p class="error" role="alert">
        {$ui("This map changed elsewhere. Export a recovery copy of your draft, keep editing or reload the saved map.")}
        <span class="recovery-actions">
          <button type="button" class="quiet-button" disabled={busy} onclick={() => void reloadSavedMap()}
            >{$ui("Reload saved map")}</button>
          <button type="button" class="quiet-button" onclick={() => void exportDraft()}>{$ui("Export draft")}</button>
          <button type="button" class="quiet-button" onclick={() => applyEditorEvent({ type: "keep-editing" })}
            >{$ui("Keep editing")}</button>
        </span>
      </p>
    {/if}
    {#if diagnostic && (!conflict || editorState.status === "error")}
      <p class="error" role="alert" data-code={diagnosticCode}>
        {$nativeErrorText(diagnostic)}
        {#if loadFailed}
          <span class="recovery-actions">
            <button type="button" class="primary-button" onclick={() => void load()}>{$ui("Retry opening map")}</button>
          </span>
        {/if}
      </p>
    {/if}
    {#if pinsFailed && !loadFailed}
      <p class="navigation-notice" role="alert">
        {$ui("Could not read location links.")}
        <button type="button" onclick={() => void refreshFeatureLinks()}>{$ui("Retry links")}</button>
      </p>
    {/if}
    {#if capabilitiesFailed && !loadFailed}
      <p class="navigation-notice" role="alert">
        {$ui("Could not check Atlas availability.")}
        <button type="button" onclick={() => void retryAtlas()}>{$ui("Retry Atlas")}</button>
      </p>
    {/if}
    {#if physicalMap && picking}
      <p class="navigation-notice">{$ui("Physical map is open for point and feature picking.")}</p>
    {/if}
    {#if navigationNotice && !picking}
      <div role="status" class="navigation-notice">
        <span>{navigationNotice}</span>
        {#if repairLink}<button type="button" onclick={() => repairLink && onrepair?.(repairLink)}
            >{$ui("Rebind location")}</button
          >{/if}
        <button type="button" onclick={() => (navigationNotice = "")}>{$ui("Dismiss")}</button>
      </div>
    {/if}
    {#if studioOpen && epochBusy}
      <p class="navigation-notice" role="status">{$ui("Preparing Physical map…")}</p>
    {:else if studioOpen && epochError}
      <p class="navigation-notice" role="alert">{$ui("Could not open Physical map. {0}", epochError)}</p>
    {/if}
    {#if !studioOpen && studioView?.settings && studioView.settings.offsetYears !== appliedEpochOffsetYears}
      <p class="navigation-notice">
        {$ui("Physical map shows {0}. Studio keeps {1}. Geography can differ between epochs.", formatEpoch(appliedEpochOffsetYears), formatEpoch(studioView.settings.offsetYears))}
      </p>
    {/if}
    {#if notice}
      <p class="hint" role="status">{notice}</p>
    {/if}
    {#if detachLayer && isPhysicalDerivedLayerId(detachLayer.id)}
      {@const detachAll = physicalFeaturesForLayer(derivedPhysical, detachLayer.id)}
      {@const detachSelected = selectedPhysicalFeatures(derivedPhysical, detachLayer.id, selectedFeatureIds)}
      <DetachPhysicalLayerDialog
        sourceLayerName={detachLayer.name}
        epochOffsetYears={appliedEpochOffsetYears}
        selectedFeatureCount={detachSelected.length}
        totalSourceLayerFeatureCount={detachAll.length}
        initialScope={detachSelected.length > 0 && detachSelected.length < detachAll.length ? "selected" : "layer"}
        {busy}
        error={detachError}
        onconfirm={(scope) => void confirmDetach(scope)}
        oncancel={() => {
          detachLayerId = null;
          detachError = "";
        }} />
    {/if}
    {#if atlasOpen && mapId}
      <AtlasRenderPanel
        {mapId}
        epochOffsetYears={appliedEpochOffsetYears}
        viewerLayers={layers}
        seed={studioExport}
        {lastExportSelection}
        onpresetssaved={(presets) => studioApi?.updatePresets(presets)}
        onlayerschange={(selection) => {
          lastExportSelection = selection;
        }}
        onclose={() => (atlasOpen = false)} />
    {/if}
    <div
      class="editor-body"
      class:hide-panel={!panelOpen}
      class:wide-frame={wideFrame}
      class:studio={studioOpen}
      inert={atlasOpen || busy || loadFailed}
      aria-busy={mapViewLoading}
      style={`--sidebar-width: ${sidebarWidth}px`}>
      {#if !studioOpen}
        <MapEditorTools
          {tool}
          sketching={!!sketch}
          {canDraw}
          {physicalMap}
          {mapId}
          {snapEnabled}
          {snapConfigOpen}
          {canUndo}
          {canRedo}
          editorReady={Boolean(editor)}
          onset={setTool}
          ontogglesnap={toggleSnapEnabled}
          ontogglesnapconfig={() => (snapConfigOpen = !snapConfigOpen)}
          onundo={undoEdit}
          onredo={redoEdit} />
        <aside class="map-layers-panel" aria-label={$ui("Map layers")} inert={!!sketch}>
          {#if frame && !frame.focusMode && !suspended}
            {@render frame.frameList()}
          {/if}
          <div class="map-panel-head">
            <div class="map-panel-head-copy">
              <span class="panel-kicker">{$ui("Map layers")}</span>
              <strong>{$ui(layerCount === 1 ? "{0} layer" : "{0} layers", layerCount)} · {$ui(shapeCount === 1 ? "{0} shape" : "{0} shapes", shapeCount)}</strong>
              <small class="map-panel-subtitle"
                >{unitsLabel}{listedRasters.length
                  ? $ui(listedRasters.length === 1 ? " · {0} raster" : " · {0} rasters", listedRasters.length)
                  : ""}</small>
            </div>
            <button
              type="button"
              class="panel-icon-btn"
              aria-label={$ui("Add vector layer")}
              title={$ui("Add vector layer")}
              disabled={busy || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS}
              onclick={() => addLayer()}>
              <SquarePlus size={15} strokeWidth={1.8} aria-hidden="true" />
            </button>
          </div>

          <div class="map-search-wrap">
            <div class="map-search" class:open={searchOpen}>
              <label>
                <Search size={14} strokeWidth={1.8} aria-hidden="true" />
                <input
                  type="search"
                  placeholder={$ui("Search features…")}
                  aria-label={$ui("Search map features")}
                  bind:value={featureSearch}
                  onfocus={() => (searchOpen = true)}
                  onblur={() => setTimeout(() => (searchOpen = false), 180)} />
                {#if featureSearch.trim()}
                  <button
                    type="button"
                    class="search-clear"
                    aria-label={$ui("Clear search")}
                    onclick={() => (featureSearch = "")}>×</button>
                {/if}
              </label>
              {#if searchOpen && featureSearch.trim()}
                <div class="map-search-results" role="listbox" aria-label={$ui("Map search results")}>
                  {#if mapSearchResults.length === 0}
                    <p class="search-empty">{$ui("No matching features.")}</p>
                  {:else}
                    {#each mapSearchResults as result (result.featureId)}
                      {@const hidden =
                        !physicalMap && layers.find((layer) => layer.id === result.layerId)?.defaultVisible === false}
                      <button
                        disabled={hidden}
                        type="button"
                        role="option"
                        aria-selected={selectedFeatureIds.includes(result.featureId)}
                        onclick={() => focusSearchResult(result.featureId, result.layerId)}>
                        <span class="result-name">{result.name}</span>
                        <span class="result-meta"
                          >{result.semanticType} · {result.layerName}{hidden
                            ? " · Show layer to select"
                            : ""}{result.linkedEntityName ? ` · ${result.linkedEntityName}` : ""}</span>
                      </button>
                    {/each}
                  {/if}
                </div>
              {/if}
            </div>
          </div>

          <div class="map-panel-body">
            <!-- Layers -->
            <details class="map-section-group" open={!layersCollapsed}>
              <summary
                onclick={(event) => {
                  event.preventDefault();
                  layersCollapsed = !layersCollapsed;
                }}>
                <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
                <strong>{$ui("Layers")}</strong>
                <span class="section-count">{layerCount}</span>
              </summary>
              <div class="section-body">
                {#if physicalMap}
                  <p class="section-note"> {$ui("Hazard layers show relative generated rates; they are not real-world predictions.")} </p>
                {/if}
                <div class="quick-add-row">
                  <button
                    type="button"
                    class="quiet-button small"
                    disabled={busy || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS}
                    onclick={() => addLayer()}>
                    {physicalMap ? $ui("Add vector") : $ui("Drawing layer")}
                  </button>
                  {#if !physicalMap}
                    <button
                      type="button"
                      class="quiet-button small"
                      aria-expanded={creatingOverlay}
                      onclick={() => (creatingOverlay = !creatingOverlay)}>{$ui("Overlay")}</button>
                  {/if}
                  {#if !frame}
                    <button
                      type="button"
                      class="quiet-button small"
                      disabled={physicalMap || busy || rasterLayerCount >= IMAGE_MAX_RASTER_LAYERS}
                      onclick={() => void addRasterLayer()}>
                      {physicalMap ? $ui("Add raster layer") : $ui("PNG layer")}
                    </button>{/if}
                  <button
                    type="button"
                    class="ghost-btn small"
                    class:active={snapConfigOpen}
                    aria-pressed={snapConfigOpen}
                    onclick={() => (snapConfigOpen = !snapConfigOpen)}
                    title={$ui("Snap settings")}>
                    <Settings2 size={13} strokeWidth={1.8} aria-hidden="true" /> {$ui("Snap")} </button>
                </div>
                {#if snapConfigOpen}
                  <div class="snap-config" aria-label={$ui("Snap settings")}>
                    <label
                      ><input type="checkbox" bind:checked={snapVertex} onchange={syncSnapToEditor} /> {$ui("Vertex")}</label>
                    <label><input type="checkbox" bind:checked={snapEdge} onchange={syncSnapToEditor} /> {$ui("Edge")}</label>
                    <label
                      ><input type="checkbox" bind:checked={snapIntersection} onchange={syncSnapToEditor} /> {$ui("Intersection")}</label>
                    {#if !physicalMap}
                      <small>{$ui("Use visible locked layers as snap targets without unlocking them.")}</small>
                      {#each listedLayers.filter((layer) => isVectorLayer(layer) && layer.id !== BASE_LAYER_ID && layer.locked && layer.defaultVisible) as reference (reference.id)}
                        <label
                          ><input
                            type="checkbox"
                            aria-label={$ui("Snap to {0}", reference.name)}
                            checked={snapTargetLayerIds.has(reference.id)}
                            onchange={() => toggleSnapTargetLayer(reference.id)} />{reference.name}</label>
                      {/each}
                    {/if}
                  </div>
                {/if}

                {#snippet layerBookCard(layer: MapLayerDefinition)}
                  {@const shapes = shapesByLayer.get(layer.id) ?? []}
                  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                  <div
                    class="layer-card"
                    data-drawing-layer={!physicalMap && layerAcceptsEdits(layer) ? layer.id : undefined}
                    class:shape-target={shapeDropTarget === layer.id}
                    class:active={layer.id === activeLayerId}
                    class:locked={layer.locked}
                    class:immutable={immutablePhysicalLayerIds.has(layer.id)}
                    role="listitem"
                    draggable={!draggingShapes && !immutablePhysicalLayerIds.has(layer.id)}
                    ondragstart={() => (draggingLayerId = layer.id)}
                    ondragover={(event) => event.preventDefault()}
                    ondrop={(event) => {
                      event.preventDefault();
                      if (draggingLayerId) dropLayer(draggingLayerId, layer.id);
                      draggingLayerId = null;
                    }}>
                    <div class="layer-card-main">
                      <span class="drag-handle" aria-hidden="true" title={$ui("Drag to reorder")}>
                        <GripVertical size={12} strokeWidth={1.8} />
                      </span>
                      <span class="layer-kind-icon" aria-hidden="true">
                        {#if isRasterLayer(layer)}
                          <ImageIcon size={13} strokeWidth={1.8} />
                        {:else if isOverlayLayer(layer)}
                          <Hexagon size={13} strokeWidth={1.8} />
                        {:else}
                          <Layers size={13} strokeWidth={1.8} />
                        {/if}
                      </span>
                      <button
                        class="layer-name"
                        type="button"
                        aria-pressed={layer.id === activeLayerId}
                        onkeydown={(event) => {
                          if (event.target === event.currentTarget) onLayerKey(event, layer);
                        }}
                        onclick={() => switchLayer(layer.id)}>
                        {#if renamingId === layer.id}
                          <input
                            value={layer.name}
                            aria-label={$ui("Layer name")}
                            use:focusOnMount
                            onblur={(event) => void renameLayer(layer, event.currentTarget.value)}
                            onkeydown={(event) => {
                              if (event.key === "Enter") void renameLayer(layer, event.currentTarget.value);
                              if (event.key === "Escape") renamingId = null;
                            }} />
                        {:else}
                          <span class="layer-name-text">
                            {#if !physicalMap && isVectorLayer(layer)}
                              <span
                                class="layer-swatch"
                                style:background={layer.style.fill}
                                style:border-color={layer.style.stroke}></span>
                            {/if}{layer.name}
                          </span>
                          <span class="layer-meta"
                            >{layer.kind === "vector" && layer.overlayFamily
                              ? overlayFamilyLabel(layer.overlayFamily)
                              : $ui(layer.kind)} · {isRasterLayer(layer)
                              ? $ui("raster")
                              : $ui(shapes.length === 1 ? "{0} shape" : "{0} shapes", shapes.length)}{layer.locked
                              ? $ui(" · locked")
                              : ""}{!layer.defaultVisible ? $ui(" · hidden") : ""}</span>
                        {/if}
                      </button>
                      <div class="layer-card-actions">
                        <button
                          type="button"
                          class="mini-icon"
                          class:off={!layer.defaultVisible}
                          aria-pressed={layer.defaultVisible}
                          aria-label={layer.defaultVisible ? $ui("Hide {0}", layer.name) : $ui("Show {0}", layer.name)}
                          title={layer.defaultVisible ? $ui("Hide") : $ui("Show")}
                          onclick={() => void toggleVisible(layer)}
                          >{#if layer.defaultVisible}<Eye size={14} strokeWidth={1.8} />{:else}<EyeOff
                              size={14}
                              strokeWidth={1.8} />{/if}</button>
                        {#if !immutablePhysicalLayerIds.has(layer.id)}
                          <button
                            type="button"
                            class="mini-icon"
                            class:off={!layer.locked}
                            aria-pressed={layer.locked}
                            aria-label={layer.locked ? $ui("Unlock {0}", layer.name) : $ui("Lock {0}", layer.name)}
                            title={layer.locked ? $ui("Unlock") : $ui("Lock")}
                            onclick={() => void toggleLock(layer)}
                            >{#if layer.locked}<Lock size={14} strokeWidth={1.8} />{:else}<LockOpen
                                size={14}
                                strokeWidth={1.8} />{/if}</button>
                        {/if}
                        {#if physicalMap && isVectorLayer(layer) && isPhysicalDerivedLayerId(layer.id)}
                          <button
                            type="button"
                            class="mini-icon"
                            aria-label={$ui("Detach {0} for editing", layer.name)}
                            title={$ui("Detach for editing")}
                            disabled={busy ||
                              epochBusy ||
                              physicalFeaturesForLayer(derivedPhysical, layer.id).length === 0}
                            onclick={() => openDetachDialog(layer)}><Scissors size={14} strokeWidth={1.8} /></button>
                        {/if}
                        <button
                          type="button"
                          class="mini-icon customize-btn"
                          class:active={openCustomizeLayerId === layer.id}
                          aria-label={$ui("Customize {0}", layer.name)}
                          aria-expanded={openCustomizeLayerId === layer.id}
                          title={$ui("Customize")}
                          onclick={(event) => {
                            event.stopPropagation();
                            openCustomizeLayerId = openCustomizeLayerId === layer.id ? null : layer.id;
                          }}><SlidersHorizontal size={14} strokeWidth={1.8} /></button>
                      </div>
                    </div>

                    {#if !immutablePhysicalLayerIds.has(layer.id)}
                      <div class="layer-card-toolbar">
                        <button
                          type="button"
                          class="toolbar-btn"
                          aria-label={$ui("Rename {0}", layer.name)}
                          title={$ui("Rename")}
                          onclick={() => (renamingId = layer.id)}><Pencil size={12} strokeWidth={1.8} /></button>
                        <button
                          type="button"
                          class="toolbar-btn"
                          aria-label={$ui("Move {0} up", layer.name)}
                          title={$ui("Move up")}
                          disabled={busy}
                          onclick={() => void moveLayer(layer, -1)}><ChevronUp size={12} strokeWidth={1.8} /></button>
                        <button
                          type="button"
                          class="toolbar-btn"
                          aria-label={$ui("Move {0} down", layer.name)}
                          title={$ui("Move down")}
                          disabled={busy}
                          onclick={() => void moveLayer(layer, 1)}><ChevronDown size={12} strokeWidth={1.8} /></button>
                        <button
                          type="button"
                          class="toolbar-btn"
                          aria-label={$ui("Duplicate {0}", layer.name)}
                          title={$ui("Duplicate")}
                          disabled={busy ||
                            (isRasterLayer(layer)
                              ? rasterLayerCount >= IMAGE_MAX_RASTER_LAYERS
                              : layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS)}
                          onclick={() => void duplicateLayer(layer)}><Copy size={12} strokeWidth={1.8} /></button>
                        {#if frame && isVectorLayer(layer) && layer.id !== BASE_LAYER_ID}
                          <button
                            type="button"
                            class="toolbar-btn"
                            aria-label={`Copy ${layer.name} to frame`}
                            title={layer.defaultVisible && shapes.length
                              ? "Copy layer to another frame"
                              : "Show a layer with shapes to copy it"}
                            disabled={busy || !layer.defaultVisible || !shapes.length || !!sketch}
                            onclick={() => frame?.copyToFrame(shapes.map((shape) => shape.id))}
                            ><CopyPlus size={12} /></button>
                        {/if}
                        <button
                          type="button"
                          class="toolbar-btn danger"
                          aria-label={$ui("Remove {0}", layer.name)}
                          title={$ui("Remove")}
                          onclick={() => void removeLayer(layer)}><Trash2 size={12} strokeWidth={1.8} /></button>
                      </div>
                    {/if}

                    {#if !physicalMap && isVectorLayer(layer)}
                      <LayerShapes
                        visible={layer.defaultVisible}
                        {shapes}
                        selected={selectedIds}
                        onrename={layerAcceptsEdits(layer) ? renameShape : undefined}
                        ondragshape={layerAcceptsEdits(layer) && !selectionReadOnly && drawingLayers.length > 1
                          ? (event, id) => startShapeDrag(event, layer, id)
                          : undefined}
                        onselect={(id, extend) => selectShape(layer, id, extend)}
                        onfit={(id) => editor?.fitSelection([id])} />
                    {/if}
                    {#if openCustomizeLayerId === layer.id}
                      <div class="layer-customize">
                        <div class="opacity-group">
                          <span class="customize-label">{$ui("Opacity")}</span>
                          <label class="detail-range">
                            <span>{$ui("Layer")}</span>
                            <input
                              type="range"
                              min="0"
                              max="1"
                              step="0.05"
                              value={layer.opacity}
                              aria-label={$ui("{0} layer opacity", layer.name)}
                              oninput={(event) => void setLayerOpacity(layer, Number(event.currentTarget.value))} />
                            <em>{Math.round(layer.opacity * 100)}%</em>
                          </label>
                          <label class="detail-range">
                            <span>{$ui("Fill")}</span>
                            <input
                              type="range"
                              min="0"
                              max="1"
                              step="0.05"
                              value={layer.style.fillOpacity}
                              aria-label={$ui("{0} fill opacity", layer.name)}
                              oninput={(event) =>
                                void updateStyle(layer, { fillOpacity: Number(event.currentTarget.value) })} />
                            <em>{Math.round(layer.style.fillOpacity * 100)}%</em>
                          </label>
                          <label class="detail-range">
                            <span>{$ui("Stroke")}</span>
                            <input
                              type="range"
                              min="0"
                              max="1"
                              step="0.05"
                              value={layer.style.strokeOpacity ?? 1}
                              aria-label={$ui("{0} stroke opacity", layer.name)}
                              oninput={(event) =>
                                void updateStyle(layer, { strokeOpacity: Number(event.currentTarget.value) })} />
                            <em>{Math.round((layer.style.strokeOpacity ?? 1) * 100)}%</em>
                          </label>
                        </div>
                        {#if isVectorLayer(layer)}
                          <details class="layer-advanced" open>
                            <summary>
                              <span>{$ui("Advanced style")}</span>
                              <ChevronDown size={12} strokeWidth={1.8} aria-hidden="true" />
                            </summary>
                            <div class="detail-grid">
                              <label
                                ><span>{$ui("Fill")}</span><input
                                  type="color"
                                  value={layer.style.fill}
                                  aria-label={$ui("{0} fill", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, { fill: event.currentTarget.value })} /></label>
                              <label
                                ><span>{$ui("Stroke")}</span><input
                                  type="color"
                                  value={layer.style.stroke}
                                  aria-label={$ui("{0} stroke", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, { stroke: event.currentTarget.value })} /></label>
                              <label
                                ><span>{$ui("Stroke width")}</span><input
                                  type="number"
                                  min="0"
                                  max="32"
                                  step="0.25"
                                  value={layer.style.strokeWidth}
                                  aria-label={$ui("{0} stroke width", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, {
                                      strokeWidth: Number(event.currentTarget.value),
                                    })} /></label>
                              <label
                                ><span>{$ui("Dash")}</span><input
                                  type="text"
                                  value={(layer.style.strokeDash ?? []).join(", ")}
                                  placeholder={$ui("solid")}
                                  aria-label={$ui("{0} stroke dash", layer.name)}
                                  onchange={(event) => {
                                    const values = event.currentTarget.value
                                      .split(",")
                                      .map((v) => Number(v.trim()))
                                      .filter(Number.isFinite);
                                    void updateStyle(layer, { strokeDash: values.slice(0, 16) });
                                  }} /></label>
                              <label
                                ><span>{$ui("Point radius")}</span><input
                                  type="number"
                                  min="1"
                                  max="64"
                                  step="1"
                                  value={layer.style.pointRadius}
                                  aria-label={$ui("{0} point radius", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, {
                                      pointRadius: Number(event.currentTarget.value),
                                    })} /></label>
                              <label
                                ><span>{$ui("Marker")}</span>
                                <select
                                  value={layer.style.icon ?? "circle"}
                                  aria-label={$ui("{0} marker icon", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, {
                                      icon: event.currentTarget.value === "circle" ? null : event.currentTarget.value,
                                    })}>
                                  <option value="circle">{$ui("Circle")}</option><option value="square">{$ui("Square")}</option><option
                                    value="diamond">{$ui("Diamond")}</option
                                  ><option value="triangle">{$ui("Triangle")}</option><option value="star">{$ui("Star")}</option>
                                </select>
                              </label>
                              <label
                                ><span>{$ui("Marker size")}</span><input
                                  type="number"
                                  min="4"
                                  max="256"
                                  step="1"
                                  value={layer.style.iconSize ?? 20}
                                  aria-label={$ui("{0} marker size", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, {
                                      iconSize: Number(event.currentTarget.value),
                                    })} /></label>
                              <label
                                ><span>{$ui("Label size")}</span><input
                                  type="number"
                                  min="6"
                                  max="96"
                                  step="1"
                                  value={layer.style.label?.size ?? 12}
                                  aria-label={$ui("{0} label size", layer.name)}
                                  onchange={(event) =>
                                    void updateStyle(layer, {
                                      label: {
                                        ...(layer.style.label ?? DEFAULT_VECTOR_LAYER_STYLE.label!),
                                        size: Number(event.currentTarget.value),
                                      },
                                    })} /></label>
                            </div>
                          </details>
                        {/if}
                      </div>
                    {/if}
                  </div>
                {/snippet}

                <div class="layer-book">
                  {#if physicalMap || creatingOverlay || overlayLayers.length}
                    <section class="layer-book-group" aria-label={$ui("Overlays")}>
                      <div class="layer-book-head">
                        <strong>{$ui("Overlays")}</strong>
                        <span class="section-count">{overlayLayers.length}</span>
                      </div>
                      {#if physicalMap || creatingOverlay}
                        <div class="layer-book-create">
                          <input
                            list="overlay-name-suggestions"
                            bind:value={overlayCreateName}
                            aria-label={$ui("Overlay name")}
                            placeholder={$ui("Political, kingdoms, trade…")}
                            autocomplete="off"
                            disabled={busy || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS} />
                          <datalist id="overlay-name-suggestions">
                            {#each overlayNameSuggestions() as item (item.family)}
                              <option value={item.label}></option>
                            {/each}
                          </datalist>
                          <button
                            type="button"
                            class="quiet-button small"
                            disabled={busy || layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS}
                            onclick={() => createOverlayLayer(overlayCreateName)}>
                            {$ui("New overlay")}
                          </button>
                        </div>
                      {/if}
                      {#if physicalMap}
                        <LandmassSelectionBar
                          selection={landmassSelection}
                          canCreate={!busy}
                          canAdd={Boolean(
                            overlayLayers.find((layer) => layer.id === overlayAuthoring?.activeLayerId) &&
                            !overlayLayers.find((layer) => layer.id === overlayAuthoring?.activeLayerId)?.locked &&
                            overlayLayers.find((layer) => layer.id === overlayAuthoring?.activeLayerId)?.defaultVisible,
                          ) && !(landmassSelection && !includeOccupied && !displayLandmass(landmassSelection))}
                          busy={busy || landmassBusy}
                          hint={landmassHint ||
                            (tool === "landmass" ? $ui("Click land to select the connected landmass at this epoch.") : "")}
                          bind:includeOccupied
                          showIncludeOccupied={activeOccupiedGeometries().length > 0}
                          covered={Boolean(
                            landmassSelection && !includeOccupied && !displayLandmass(landmassSelection),
                          )}
                          oncreate={createFromLandmassSelection}
                          onadd={addFromLandmassSelection}
                          oninvert={() => void invertLandmassSelection()}
                          onclear={() => clearLandmassSelection()} />
                      {/if}
                      {#if overlayLayers.length === 0}
                        <p class="empty-note">
                          {physicalMap
                            ? $ui("Select a landmass, then create an overlay, or create an overlay and draw.")
                            : $ui("Create an overlay to draw political, cultural, or other regions.")}
                        </p>
                      {:else}
                        <div class="layer-list" role="list">
                          {#each overlayLayers as layer (layer.id)}
                            {@render layerBookCard(layer)}
                          {/each}
                        </div>
                      {/if}
                    </section>
                  {/if}
                  <section class="layer-book-group" aria-label={physicalMap ? $ui("Physical") : $ui("Drawing layers")}>
                    {#if physicalMap || overlayLayers.length}
                      <div class="layer-book-head">
                        <strong>{physicalMap ? $ui("Physical") : $ui("Drawing layers")}</strong>
                        <span class="section-count">{physicalBookLayers.length}</span>
                      </div>
                    {/if}
                    {#if physicalBookLayers.length === 0}
                      <p class="empty-note">{$ui("Add a drawing layer to sketch regions, lines and points over the map.")}</p>
                    {:else}
                      <div class="layer-list" role="list">
                        {#each physicalBookLayers as layer (layer.id)}
                          {@render layerBookCard(layer)}
                        {/each}
                      </div>
                    {/if}
                  </section>
                  {#if implicitBase}
                    <section class="layer-book-group" aria-label={$ui("Imported geography")}>
                      <div class="layer-book-head"><strong>{$ui("Imported geography · Read-only")}</strong></div>
                      <LayerShapes
                        visible
                        shapes={baseShapes}
                        selected={selectedIds}
                        onselect={(id, extend) => selectShape(undefined, id, extend)}
                        onfit={(id) => editor?.fitSelection([id])} />
                    </section>
                  {/if}
                </div>
              </div>
            </details>

            {#if !physicalMap}
              <details class="map-section-group" open={!rastersCollapsed}>
                <summary
                  onclick={(event) => {
                    event.preventDefault();
                    rastersCollapsed = !rastersCollapsed;
                  }}>
                  <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
                  <strong>{$ui("Image backgrounds")}</strong>
                  <span class="section-count">{listedRasters.length}</span>
                </summary>
                <div class="section-body">
                  <p class="section-note">{unitsLabel}</p>
                  <div class="quick-add-row">
                    <button
                      type="button"
                      class="quiet-button small"
                      disabled={busy || !!sketch || listedRasters.length >= IMAGE_MAX_RASTER_LAYERS}
                      onclick={() => (frame ? frame.importFile() : void addRaster())}
                      >{frame ? $ui("Import file") : $ui("Add image")}</button>
                    <button type="button" class="quiet-button small" onclick={() => editor?.fitExtent()}>{$ui("Fit")}</button>
                    <button type="button" class="quiet-button small" onclick={() => editor?.actualPixels()}
                      >{$ui("Actual pixels")}</button>
                  </div>
                  <label class="calibrate-field">
                    <span>{$ui("Metres per unit")}</span>
                    <div class="calibrate-row">
                      <input
                        type="number"
                        min="0"
                        step="any"
                        bind:value={calibrateMetres}
                        placeholder={coordinateSpace.kind === "image" ? $ui("pixels until calibrated") : $ui("optional")}
                        aria-label={$ui("Metres per unit")} />
                      <button type="button" class="quiet-button small" onclick={() => applyCalibration()}
                        >{$ui("Calibrate")}</button>
                    </div>
                  </label>
                  {#if listedRasters.length === 0}
                    <p class="empty-note"> {$ui("No rasters yet. Add PNG, JPEG, or SVG overlays. Image maps open at exact pixel extent.")} </p>
                  {/if}
                  <div class="raster-list" role="list">
                    {#each listedRasters as raster (raster.id)}
                      {@const rasterLabel = raster.name === "Base image" && raster.assetId === commandStack?.document.descriptor.previewAssetId ? $ui("Base image") : raster.name}
                      <div class="raster-card" role="listitem">
                        <div class="raster-card-main">
                          <span class="raster-icon"><ImageIcon size={13} strokeWidth={1.8} aria-hidden="true" /></span>
                          <span class="raster-name">{rasterLabel}</span>
                          <div class="raster-actions">
                            <button
                              type="button"
                              class="mini-icon"
                              aria-pressed={raster.visible}
                              aria-label={raster.visible ? $ui("Hide {0}", rasterLabel) : $ui("Show {0}", rasterLabel)}
                              onclick={() =>
                                dispatchCommand(
                                  setBackgroundVisibilityCommand(raster.id, !raster.visible, raster.visible),
                                )}
                              >{#if raster.visible}<Eye size={14} strokeWidth={1.8} />{:else}<EyeOff
                                  size={14}
                                  strokeWidth={1.8} />{/if}</button>
                            {#if frame}
                              <button
                                type="button"
                                class="mini-icon"
                                aria-label={raster.locked ? $ui("Unlock {0}", rasterLabel) : $ui("Lock {0}", rasterLabel)}
                                title={$ui("Lock position and prevent removal")}
                                onclick={() =>
                                  dispatchCommand(
                                    replaceBackgroundCommand(raster.id, { ...raster, locked: !raster.locked }, raster),
                                  )}>
                                {#if raster.locked}<Lock size={14} />{:else}<LockOpen size={14} />{/if}
                              </button>
                            {:else}
                              <button
                                type="button"
                                class="mini-icon"
                                aria-label={$ui("Replace {0}", rasterLabel)}
                                onclick={() => void replaceRaster(raster)}
                                ><ImageIcon size={14} strokeWidth={1.8} /></button>
                            {/if}
                            <button
                              type="button"
                              class="mini-icon danger"
                              disabled={!!frame && raster.locked}
                              aria-label={$ui("Remove {0}", rasterLabel)}
                              onclick={() => removeRaster(raster)}><Trash2 size={14} strokeWidth={1.8} /></button>
                            <button
                              type="button"
                              class="mini-icon more-btn"
                              class:active={openRasterMenuId === raster.id}
                              aria-label={$ui("More actions")}
                              aria-expanded={openRasterMenuId === raster.id}
                              aria-haspopup="menu"
                              title={$ui("More")}
                              onclick={(event) => {
                                event.stopPropagation();
                                openRasterMenuId = openRasterMenuId === raster.id ? null : raster.id;
                              }}><Ellipsis size={14} strokeWidth={1.8} /></button>
                          </div>
                        </div>
                        {#if openRasterMenuId === raster.id}
                          <div class="layer-menu" role="menu" tabindex="-1" aria-label={$ui("Actions for {0}", rasterLabel)}>
                            <button
                              type="button"
                              role="menuitem"
                              class="layer-menu-item"
                              onclick={() => {
                                openRasterMenuId = null;
                                moveRaster(raster, -1);
                              }}><ChevronUp size={12} strokeWidth={1.8} /> {$ui("Move up")}</button>
                            <button
                              type="button"
                              role="menuitem"
                              class="layer-menu-item"
                              onclick={() => {
                                openRasterMenuId = null;
                                moveRaster(raster, 1);
                              }}><ChevronDown size={12} strokeWidth={1.8} /> {$ui("Move down")}</button>
                            <div class="layer-menu-separator"></div>
                            <span class="layer-menu-meta"
                              >{raster.visible ? $ui("Visible") : $ui("Hidden")} · {Math.round(raster.opacity * 100)}%</span>
                          </div>
                        {/if}
                        {#if frame && !raster.locked}
                          {@const asset = rasterAssets.get(raster.assetId)}
                          {#if asset}
                            <button
                              class="quiet-button small"
                              type="button"
                              disabled={busy || !!sketch}
                              onclick={() =>
                                frame?.positionImage({
                                  kind: "position",
                                  ref: raster,
                                  name: raster.name,
                                  width: asset.width,
                                  height: asset.height,
                                  url: asset.url,
                                })}>{$ui("Adjust placement")}</button>
                          {/if}
                        {/if}
                        <label class="detail-range small">
                          <span>{$ui("Opacity")}</span>
                          <input
                            type="range"
                            min="0"
                            max="1"
                            step="0.05"
                            value={raster.opacity}
                            aria-label={$ui("{0} opacity", rasterLabel)}
                            oninput={(event) =>
                              dispatchCommand(
                                setBackgroundOpacityCommand(
                                  raster.id,
                                  Number(event.currentTarget.value),
                                  raster.opacity,
                                ),
                              )} />
                          <em>{Math.round(raster.opacity * 100)}%</em>
                        </label>
                      </div>
                    {/each}
                  </div>
                </div>
              </details>
            {/if}

            {#if physicalMap}
              <details class="map-section-group" open={!historyCollapsed}>
                <summary
                  onclick={(event) => {
                    event.preventDefault();
                    historyCollapsed = !historyCollapsed;
                  }}>
                  <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
                  <strong>{$ui("Natural history")}</strong>
                </summary>
                <div class="section-body">
                  <div class="event-control" aria-label={$ui("Materialize natural history")}>
                    <label
                      ><span>{$ui("Event")}</span>
                      <select bind:value={eventKind} disabled={eventBusy || busy}>
                        <option value="earthquake">{$ui("Earthquake")}</option>
                        <option value="eruption">{$ui("Eruption")}</option>
                        <option value="storm">{$ui("Storm")}</option>
                        <option value="flood">{$ui("Flood")}</option>
                      </select>
                    </label>
                    <div class="event-grid">
                      {#if eventKind === "flood"}
                        <label
                          ><span>{$ui("Epoch (years)")}</span><input
                            type="number"
                            min="-100000"
                            max="100000"
                            step="1"
                            bind:value={eventStartYears}
                            disabled={eventBusy || busy} /></label>
                      {:else}
                        <label
                          ><span>{$ui("From (years)")}</span><input
                            type="number"
                            min="-100000"
                            max="100000"
                            step="1"
                            bind:value={eventStartYears}
                            disabled={eventBusy || busy} /></label>
                        <label
                          ><span>{$ui("To (years)")}</span><input
                            type="number"
                            min="-100000"
                            max="100000"
                            step="1"
                            bind:value={eventEndYears}
                            disabled={eventBusy || busy} /></label>
                      {/if}
                    </div>
                    <div class="event-grid">
                      <label
                        ><span>{$ui("Max events")}</span><input
                          type="number"
                          min="1"
                          max="128"
                          step="1"
                          bind:value={eventMaxEvents}
                          disabled={eventBusy || busy} /></label>
                      {#if eventKind !== "flood"}
                        <label
                          ><span>{$ui("Hazard seed")}</span><input
                            type="number"
                            min="0"
                            step="1"
                            bind:value={eventHazardSeed}
                            disabled={eventBusy || busy} /></label>
                      {/if}
                    </div>
                    <button
                      type="button"
                      class="primary-button small"
                      disabled={eventBusy || busy}
                      onclick={() => void materializePhysicalEvents()}
                      >{eventBusy ? $ui("Committing…") : $ui("Commit events")}</button>
                    <p class="field-hint">
                      {#if eventKind === "flood"} {$ui("Overflowing basins at the interval midpoint become history. Terrain is not rewritten.")} {:else} {$ui("Creates revisioned entities and map links; generated hazards remain read-only and are not predictions.")} {/if}
                    </p>
                    {#if eventNotice}<p class="field-hint" role="status">{eventNotice}</p>{/if}
                  </div>
                </div>
              </details>
            {/if}

            {#if selectedOpFeatures.length > 0 || geometryPreview || operationProgress}
              <details class="map-section-group" open>
                <summary>
                  <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
                  <strong>{$ui("Geometry")}</strong>
                  <span class="section-count">{selectedOpFeatures.length}</span>
                </summary>
                <div class="section-body">
                  <MapGeometryOps
                    features={selectedOpFeatures}
                    preview={geometryPreview}
                    progress={operationProgress}
                    bind:bufferDistance
                    bind:simplifyTolerance
                    notice={operationNotice}
                    onrun={startGeometryOperation}
                    oncommit={commitGeometryPreview}
                    oncancel={cancelGeometryPreview} />
                </div>
              </details>
            {/if}

            {#if selectedFeatures.length > 0}
              {@const primary = selectedFeatures[0]}
              {@const primaryLabel =
                primary.properties.daena.label ?? selectionStyles[0].label ?? defaultFeatureLabel(primary)}
              {@const primaryStyle = selectionStyles[0]}
              {@const linkedEntity = selectedFeatures.length === 1 ? featureLinks.get(primary.id) : null}
              <details class="map-section-group" class:feature-inspector={wideFrame} open>
                <summary>
                  <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
                  <strong
                    >{selectedFeatures.length === 1
                      ? $ui("Selected feature")
                      : $ui("{0} features", selectedFeatures.length)}</strong>
                </summary>
                <div class="section-body">
                  <div class="selection-head">
                    <strong class="selection-title"
                      >{selectedFeatures.length === 1
                        ? (featureName(primary) ?? $ui("Untitled feature"))
                        : $ui("{0} features selected", selectedFeatures.length)}</strong>
                    <p class="section-note"> {$ui("{0} · {1} vertices", $ui(primary.geometry.type), selectedFeatures.reduce((sum, f) => sum + featureVertexCount(f), 0))}{#if selectedFeatures.length === 1}
                        · {featureSemanticType(primary)}{/if}
                    </p>
                  </div>

                  {#if selectionReadOnly}<p class="section-note">{$ui("This selection includes a read-only layer.")}</p>{/if}
                  <fieldset class="feature-fields" disabled={selectionReadOnly}>
                    {#if selectedFeatures.length === 1}
                      <label class="field"
                        ><span>{$ui("Name")}</span><input
                          value={featureName(primary) ?? ""}
                          maxlength="256"
                          aria-label={$ui("Feature name")}
                          disabled={selectionReadOnly}
                          onchange={(event) =>
                            renameSelectedFeature(event.currentTarget.value.trim() || null)} /></label>
                    {/if}
                    <label class="field"
                      ><span>{$ui("Semantic type")}</span>
                      <select
                        value={mixedTypes ? "" : featureSemanticType(primary)}
                        aria-label={$ui("Feature semantic type")}
                        onchange={(event) =>
                          setSelectedSemanticType(
                            event.currentTarget.value as VectorFeature["properties"]["daena"]["semanticType"],
                          )}>
                        {#if mixedTypes}<option value="" disabled>{$ui("Mixed types")}</option>{/if}
                        <option value="land">{$ui("Land")}</option><option value="lake">{$ui("Lake")}</option><option value="region"
                          >{$ui("Region")}</option
                        ><option value="route">{$ui("Route")}</option><option value="marker">{$ui("Marker")}</option><option
                          value="custom">{$ui("Custom")}</option>
                      </select>
                    </label>
                    <label class="field"
                      ><span>{$ui("Layer")}</span>
                      <select
                        value={mixedLayers ? "" : featureLayerId(primary)}
                        aria-label={$ui("Feature layer")}
                        onchange={(event) => moveSelectedToLayer(event.currentTarget.value)}>
                        {#if mixedLayers}<option value="" disabled>{$ui("Mixed layers")}</option>{/if}
                        {#each listedLayers.filter((l) => isVectorLayer(l) && l.id !== "base" && l.defaultVisible && !l.locked) as layer}
                          <option value={layer.id}>{layer.name}</option>
                        {/each}
                      </select>
                    </label>

                    <details class="sub-section">
                      <summary>{$ui(styleSource)}{mixedStyle.size ? $ui(" · Mixed values") : ""}</summary>
                      <div class="detail-grid compact">
                        <label
                          ><span>{$ui("Fill")}{mixedStyle.has("fill") ? $ui(" · Mixed") : ""}</span><input
                            type="color"
                            value={primaryStyle.fill ?? "#8f6fd1"}
                            onchange={(event) => updateSelectedStyle({ fill: event.currentTarget.value })} /></label>
                        <label
                          ><span>{$ui("Fill opacity")}{mixedStyle.has("fillOpacity") ? $ui(" · Mixed") : ""}</span>
                          <div class="range-with-value">
                            <input
                              type="range"
                              min="0"
                              max="1"
                              step="0.05"
                              value={primaryStyle.fillOpacity ?? 0.35}
                              oninput={(event) =>
                                updateSelectedStyle({ fillOpacity: Number(event.currentTarget.value) })} /><small
                              >{Math.round((primaryStyle.fillOpacity ?? 0.35) * 100)}%</small>
                          </div>
                        </label>
                        <label
                          ><span>{$ui("Stroke")}{mixedStyle.has("stroke") ? $ui(" · Mixed") : ""}</span><input
                            type="color"
                            value={primaryStyle.stroke ?? "#5e4893"}
                            onchange={(event) => updateSelectedStyle({ stroke: event.currentTarget.value })} /></label>
                        <label
                          ><span>{$ui("Stroke opacity")}{mixedStyle.has("strokeOpacity") ? $ui(" · Mixed") : ""}</span>
                          <div class="range-with-value">
                            <input
                              type="range"
                              min="0"
                              max="1"
                              step="0.05"
                              value={primaryStyle.strokeOpacity ?? 1}
                              oninput={(event) =>
                                updateSelectedStyle({ strokeOpacity: Number(event.currentTarget.value) })} /><small
                              >{Math.round((primaryStyle.strokeOpacity ?? 1) * 100)}%</small>
                          </div>
                        </label>
                        <label
                          ><span>{$ui("Width")}{mixedStyle.has("strokeWidth") ? $ui(" · Mixed") : ""}</span><input
                            type="number"
                            min="0"
                            max="32"
                            step="0.25"
                            value={primaryStyle.strokeWidth ?? 1.5}
                            onchange={(event) =>
                              updateSelectedStyle({ strokeWidth: Number(event.currentTarget.value) })} /></label>
                        <label
                          ><span>{$ui("Point radius")}{mixedStyle.has("pointRadius") ? $ui(" · Mixed") : ""}</span><input
                            type="number"
                            min="1"
                            max="64"
                            step="1"
                            value={primaryStyle.pointRadius ?? 5}
                            onchange={(event) =>
                              updateSelectedStyle({ pointRadius: Number(event.currentTarget.value) })} /></label>
                        <label
                          ><span>{$ui("Marker")}{mixedStyle.has("icon") ? $ui(" · Mixed") : ""}</span>
                          <select
                            value={primaryStyle.icon ?? "circle"}
                            onchange={(event) =>
                              updateSelectedStyle({
                                icon: event.currentTarget.value === "circle" ? null : event.currentTarget.value,
                              })}>
                            <option value="circle">{$ui("Circle")}</option><option value="square">{$ui("Square")}</option><option
                              value="diamond">{$ui("Diamond")}</option
                            ><option value="triangle">{$ui("Triangle")}</option><option
                              value="star">{$ui("Star")}</option>
                          </select>
                        </label>
                      </div>
                      <button type="button" class="quiet-button small" onclick={clearSelectedOverrides}
                        >{$ui("Use layer style")}</button>
                    </details>

                    <details class="sub-section">
                      <summary>{$ui("Label")}</summary>
                      <div class="detail-grid compact">
                        <label
                          ><span>{$ui("Source")}</span><select
                            value={primaryLabel.source}
                            onchange={(event) =>
                              updateSelectedLabel({ source: event.currentTarget.value as "name" | "explicit" })}
                            ><option value="name">{$ui("Feature name")}</option><option value="explicit">{$ui("Custom text")}</option
                            ></select
                          ></label>
                        {#if primaryLabel.source === "explicit"}
                          <label
                            ><span>{$ui("Text")}</span><input
                              type="text"
                              maxlength="512"
                              value={primaryLabel.text ?? ""}
                              onchange={(event) => updateSelectedLabel({ text: event.currentTarget.value })} /></label>
                        {/if}
                        <label
                          ><span>{$ui("Size")}</span><input
                            type="number"
                            min="6"
                            max="96"
                            value={primaryLabel.size}
                            onchange={(event) =>
                              updateSelectedLabel({ size: Number(event.currentTarget.value) })} /></label>
                        <label
                          ><span>{$ui("Color")}</span><input
                            type="color"
                            value={primaryLabel.color}
                            onchange={(event) => updateSelectedLabel({ color: event.currentTarget.value })} /></label>
                        <label
                          ><span>{$ui("Halo")}</span><input
                            type="color"
                            value={primaryLabel.haloColor}
                            onchange={(event) =>
                              updateSelectedLabel({ haloColor: event.currentTarget.value })} /></label>
                        <label
                          ><span>{$ui("Halo width")}</span><input
                            type="number"
                            min="0"
                            max="16"
                            step="0.5"
                            value={primaryLabel.haloWidth}
                            onchange={(event) =>
                              updateSelectedLabel({ haloWidth: Number(event.currentTarget.value) })} /></label>
                        <label
                          ><span>{$ui("Placement")}</span><select
                            value={primaryLabel.placement}
                            onchange={(event) =>
                              updateSelectedLabel({ placement: event.currentTarget.value as MapLabelV2["placement"] })}
                            ><option value="point">{$ui("Point")}</option><option value="line">{$ui("Line")}</option><option
                              value="interior">{$ui("Interior")}</option
                            ></select
                          ></label>
                        <label
                          ><span>{$ui("Rotation")}</span><input
                            type="number"
                            min="-360"
                            max="360"
                            value={primaryLabel.rotation}
                            onchange={(event) =>
                              updateSelectedLabel({ rotation: Number(event.currentTarget.value) })} /></label>
                        <label
                          ><span>{$ui("Min zoom")}</span><input
                            type="number"
                            min="0"
                            max="24"
                            placeholder={$ui("none")}
                            value={primaryLabel.minZoom ?? ""}
                            onchange={(event) =>
                              updateSelectedLabel({
                                minZoom: event.currentTarget.value === "" ? null : Number(event.currentTarget.value),
                              })} /></label>
                        <label
                          ><span>{$ui("Max zoom")}</span><input
                            type="number"
                            min="0"
                            max="24"
                            placeholder={$ui("none")}
                            value={primaryLabel.maxZoom ?? ""}
                            onchange={(event) =>
                              updateSelectedLabel({
                                maxZoom: event.currentTarget.value === "" ? null : Number(event.currentTarget.value),
                              })} /></label>
                      </div>
                    </details>

                    {#if selectedFeatures.length === 1}
                      <details class="sub-section">
                        <summary>{$ui("Custom properties")}</summary>
                        {#each Object.entries(primary.properties.daena.custom) as [key, value] (key)}
                          <div class="property-row">
                            <span><strong>{key}</strong> {String(value ?? "null")}</span>
                            <button
                              type="button"
                              class="mini-icon danger"
                              aria-label={$ui("Remove {0}", key)}
                              onclick={() => removeCustomProperty(key)}><Trash2 size={12} strokeWidth={1.8} /></button>
                          </div>
                        {/each}
                        <div class="property-editor">
                          <input placeholder={$ui("Key")} aria-label={$ui("Custom property key")} bind:value={customKey} />
                          <input placeholder={$ui("Value")} aria-label={$ui("Custom property value")} bind:value={customValue} />
                          <button type="button" class="quiet-button small" onclick={addCustomProperty}>{$ui("Add")}</button>
                        </div>
                      </details>
                    {/if}
                  </fieldset>
                  {#if selectedFeatures.length === 1}
                    <div class="linked-entity-card">
                      <strong>{$ui("Linked entity")}</strong>
                      {#if linkedEntity}
                        <span class="linked-name">{linkedEntity.label || $ui("Linked entry")}</span>
                        <div class="quick-add-row">
                          <button
                            type="button"
                            class="quiet-button small"
                            onclick={() => onopen?.(linkedEntity.entityId)}>{$ui("Open")}</button>
                          <button
                            type="button"
                            class="quiet-button small"
                            onclick={() => openLinkPanel(pickAnchorFor(primary))}>{$ui("Manage link")}</button>
                        </div>
                      {:else}
                        <span class="section-note"
                          >{$ui("No entity linked. Deleted targets remain visible as unresolved links.")}</span>
                        <button
                          type="button"
                          class="quiet-button small"
                          disabled={!!frame?.draft}
                          onclick={() => openLinkPanel(pickAnchorFor(primary))}>{$ui("Link entity")}</button>
                      {/if}
                    </div>
                  {/if}

                  <div class="quick-add-row">
                    <button
                      type="button"
                      class="quiet-button small"
                      disabled={selectionReadOnly}
                      onclick={() => duplicateSelectedFeatures()}>{$ui("Duplicate")}</button>
                    <button
                      type="button"
                      class="quiet-button small"
                      onclick={() => editor?.fitSelection(selectedFeatureIds)}>{$ui("Fit")}</button>
                    <button
                      type="button"
                      class="quiet-button small danger"
                      disabled={selectionReadOnly}
                      onclick={() => deleteSelectedFeatures()}>{$ui("Delete")}</button>
                  </div>
                  <p class="field-hint">
                    {physicalMap
                      ? $ui("Shift-click adds to selection. Alt-click a vertex to delete it.")
                      : $ui("Shift-click adds to selection. Choose Edit points to reshape. Alt-click a vertex to delete it.")}
                  </p>
                </div>
              </details>
            {/if}

            {#if !physicalMap}
              <p class="section-note foot-note">
                {$ui("Draw on a visible, unlocked drawing layer. Base geography stays read-only.")}
              </p>
            {/if}
          </div>
          {#if wideFrame && frame && !selectedFeatures.length}
            <aside class="feature-inspector" aria-label={$ui("Map properties")}>
              {@render frame.frameDetails()}
              <div class="target-summary">
                <span class="panel-kicker">{$ui("Drawing on")}</span>
                <strong>{canDraw ? activeLayer?.name : $ui("Choose a visible, unlocked layer")}</strong>
                <span class="section-note">{$ui("{0} shape(s)", shapeCount)} · {unitsLabel}</span>
              </div>
            </aside>
          {/if}
        </aside>

        <button
          type="button"
          class="sidebar-resizer"
          aria-label={$ui("Resize sidebar")}
          title={$ui("Drag to resize")}
          onpointerdown={startSidebarResize}></button>
      {/if}
      {#if physicalMap && !studioOpen}
        <div class="stage">
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div
            class="canvas"
            class:picking={picking || linkArming}
            class:panning={spacePanning || tool === "static"}
            tabindex="0"
            role="application"
            aria-label={$ui("Physical world map")}>
            <div class="map-host" bind:this={host}></div>
            {#if editor}
              <MapViewControls
                zoom={defaultView.zoom}
                min={0}
                max={viewMaxZoom}
                onzoom={(zoom) => editor?.setZoom(zoom)}
                onpan={(x, y) => editor?.panCardinal(x > 0 ? 1 : x < 0 ? -1 : 0, y > 0 ? 1 : y < 0 ? -1 : 0)} />
            {/if}
            <div class="epoch-panel">
              <EpochControl
                value={epochOffsetYears}
                disabled={busy || epochBusy || dirty || mountingPhysicalEditor}
                oncommit={commitEpoch} />
              {#if epochError && !dirty}
                <p class="epoch-dirty-hint" role="alert">{$nativeErrorText(epochError)}</p>
              {:else if dirty}
                <p class="epoch-dirty-hint" role="status">
                  {$ui("Save or undo authored changes before changing the physical epoch.")}
                </p>
              {/if}
            </div>
            {#if mountingPhysicalEditor}
              <div class="map-busy map-busy-opening" role="status" aria-live="polite">
                <LoaderCircle class="map-busy-spinner" size={28} strokeWidth={1.7} aria-hidden="true" />
                <strong>{$ui("Opening Physical map")}</strong>
                <span>{$ui("Preparing the world canvas…")}</span>
              </div>
            {:else if busy || epochBusy}
              <div class="map-busy" role="status">
                <strong>{epochPhase || (busy ? $ui("Loading…") : $ui("Working…"))}</strong>
                {#if epochProgress}<span>{epochProgress.completed} / {epochProgress.total}</span>{/if}
              </div>
            {/if}
          </div>
        </div>
      {:else if studioOpen && mapId}
        <div class="canvas" role="group" aria-label={$ui("Atlas Studio")}>
          <AtlasStudioView
            {mapId}
            {mapName}
            {focused}
            takePreviewLocation={(id) => session.takePreviewLocation(id)}
            viewerLayers={layers}
            {overlayAuthoring}
            {linkEdits}
            {changeLocation}
            resume={studioView}
            bind:loading={studioLoading}
            bind:stage={studioStage}
            onready={(api) => (studioApi = api)} />
        </div>
      {:else}
        <div class="stage authored-stage">
          {#if editor && !pickArmed && !linkPanelOpen}
            <div class="drawing-bar" role="group" aria-label={$ui("Drawing controls")}>
              <strong>{$ui(toolNames[tool])}</strong>
              {#if overlapChoices.length > 1 && (tool === "select" || tool === "static")}
                <select
                  aria-label={$ui("Select underneath")}
                  value=""
                  onchange={(event) => {
                    editor?.selectFeatureIds([event.currentTarget.value]);
                    event.currentTarget.value = "";
                  }}>
                  <option value="" disabled>{$ui("Select underneath ({0})", overlapChoices.length)}</option>
                  {#each overlapChoices as choice (choice.id)}
                    <option value={choice.id}>{selectedIds.has(choice.id) ? "✓ " : ""}{choice.label}</option>
                  {/each}
                </select>
              {/if}
              {#if sketch}
                <span role="status"
                  >{$ui(sketch.points === 1 ? "{0} point" : "{0} points", sketch.points)} · {activeLayer?.name}</span>
                {#if sketch.issue}
                  <span class="outline-error" role="alert">{$ui("{0} Undo the last point to correct it.", sketch.issue)}</span>
                {/if}
                {#if tool === "rectangle"}
                  <span>{$ui("Click the opposite corner")}</span>
                {:else}
                  <button
                    type="button"
                    class="primary-button small"
                    disabled={!sketch.canFinish}
                    title={$ui("Finish (Enter)")}
                    onclick={() => editor?.finishSketch()}>{$ui("Finish")}</button>
                  <button
                    type="button"
                    class="quiet-button small"
                    title={$ui("Undo point (Backspace)")}
                    onclick={() => editor?.undoPoint()}>{$ui("Undo point")}</button>
                {/if}
                <button
                  type="button"
                  class="quiet-button small"
                  title={$ui("Cancel (Escape)")}
                  onclick={() => editor?.cancelSketch()}>{$ui("Cancel")}</button>
                {#if snapEnabled}
                  <button
                    type="button"
                    class="quiet-button small"
                    aria-pressed={sketchSnapPaused}
                    title={$ui("Temporarily toggle snapping for this sketch (\\)")}
                    onclick={toggleSketchSnap}>
                    {sketchSnapPaused ? $ui("Resume snap") : $ui("Pause snap")}
                  </button>
                {/if}
              {:else if tool === "edit-points"}
                <span role="status"
                  >{vertex?.message || $ui("Drag a point, click an edge to insert, or select a point to remove.")}</span>
                <button
                  type="button"
                  class="quiet-button small"
                  disabled={!vertex?.removable}
                  title={vertex?.chosen
                    ? $ui("Remove selected point (Delete)")
                    : $ui("Click a point first, or Alt-click to remove it")}
                  onclick={() => editor?.removeVertex()}>{$ui("Remove point")}</button>
                <button type="button" class="quiet-button small" onclick={() => setTool("select")}>{$ui("Done")}</button>
              {:else if selectedFeatures.length === 1 && featureLayerId(selectedFeatures[0]) === BASE_LAYER_ID}
                <span>{$ui("Read-only geography")}</span>
                <button
                  type="button"
                  class="quiet-button small"
                  onclick={copyBaseShape}
                  disabled={draft.features.length >= VECTOR_MAX_FEATURES ||
                    layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS}>
                  {$ui("Copy to drawing layer")}
                </button>
              {:else if selectedFeatures.length && !selectionReadOnly && (tool === "select" || tool === "static")}
                {#if selectedFeatures.length === 1}
                  <input
                    aria-label={$ui("Shape name")}
                    maxlength="256"
                    placeholder={$ui("Name this shape")}
                    value={featureName(selectedFeatures[0]) ?? ""}
                    onchange={(event) => renameSelectedFeature(event.currentTarget.value.trim() || null)} />
                  {#if selectedFeatures[0].geometry.type !== "Point"}
                    <button type="button" class="quiet-button small" onclick={() => setTool("edit-points")}
                      >{$ui("Edit points")}</button>
                  {/if}
                {:else}
                  <span>{$ui("{0} selected", selectedFeatures.length)}</span>
                {/if}
                {#each ["fill", "stroke"] as key}
                  {@const field = key === "fill" ? "fill" : "stroke"}
                  {@const title = field === "fill" ? $ui("Fill") : $ui("Stroke")}
                  {#if field === "stroke" || selectedFeatures.some((f) => !f.geometry.type.includes("Line"))}
                    <label
                      class="quick-color"
                      class:mixed={mixedStyle.has(field)}
                      title={mixedStyle.has(field) ? $ui(field === "fill" ? "Mixed fill colors" : "Mixed stroke colors") : $ui(styleSource)}>
                      {title}{mixedStyle.has(field) ? $ui(" · Mixed") : ""}
                      <input
                        type="color"
                        aria-label={$ui(field === "fill" ? "Shape fill" : "Shape stroke")}
                        value={selectionStyles[0][field]}
                        onchange={(event) => updateSelectedStyle({ [field]: event.currentTarget.value })} />
                    </label>
                  {/if}
                {/each}
                <button type="button" class="quiet-button small" onclick={duplicateSelectedFeatures}>{$ui("Duplicate")}</button>
                {#if frame}
                  <button
                    type="button"
                    class="quiet-button small"
                    disabled={busy}
                    onclick={() => frame?.copyToFrame(selectedFeatureIds)}>{$ui("Copy to frame…")}</button>
                {/if}
                {#if drawingLayers.length > 1}
                  <select
                    aria-label={$ui("Move shapes to layer")}
                    value=""
                    onchange={(event) => {
                      moveSelectedToLayer(event.currentTarget.value);
                      event.currentTarget.value = "";
                    }}>
                    <option disabled value="">{$ui("Move to layer…")}</option>
                    {#each drawingLayers as layer (layer.id)}
                      <option
                        value={layer.id}
                        disabled={selectedFeatures.every((shape) => featureLayerId(shape) === layer.id)}
                        >{layer.name}</option>
                    {/each}
                  </select>
                {/if}
                {#if lastDrawTool && canDraw}
                  <button type="button" class="quiet-button small" onclick={() => lastDrawTool && setTool(lastDrawTool)}
                    >{$ui("Draw another")}</button>
                {/if}
              {:else}
                {#if !canDraw}
                  <span
                    >{activeLayer?.locked
                      ? $ui("Layer locked")
                      : activeLayer && !activeLayer.defaultVisible
                        ? $ui("Layer hidden")
                        : $ui("Choose a drawing layer")}</span>
                {/if}
                {#if drawingLayers.length}
                  <label
                    >{$ui("Draw on")}
                    <select
                      value={canDraw ? activeLayerId : ""}
                      onchange={(event) => switchLayer(event.currentTarget.value)}>
                      {#if !canDraw}<option value="" disabled>{$ui("Choose layer")}</option>{/if}
                      {#each drawingLayers as layer (layer.id)}<option value={layer.id}>{layer.name}</option>{/each}
                    </select>
                  </label>
                {/if}
                {#if !canDraw}
                  <button
                    class="primary-button small"
                    type="button"
                    disabled={layers.filter(isVectorLayer).length >= VECTOR_MAX_LAYERS}
                    onclick={addLayer}>{$ui("New drawing layer")}</button>
                {:else if tool === "static" || tool === "select"}
                  <button class="quiet-button small" type="button" onclick={() => setTool("polygon")}
                    >{$ui("Draw region")}</button>
                {:else if tool === "polygon" || tool === "linestring"}
                  <span>{$ui("Click to place the first point")}</span>
                {/if}
              {/if}
            </div>
          {/if}
          {#snippet mapNavigation()}
            {#if editor}
              <div class="inline-zoom" role="group" aria-label={$ui("Map view")}>
                <button
                  type="button"
                  aria-label={$ui("Zoom map out")}
                  title={$ui("Zoom map out")}
                  onclick={() => editor?.setZoom(Math.max(0, editor.currentView().zoom - 1))}
                  ><Minus size={14} /></button>
                <button
                  type="button"
                  title={$ui("Fit the map boundary inside this frame")}
                  onclick={() => editor?.fitMapBounds()}>{$ui("Fit map")}</button>
                <button
                  type="button"
                  aria-label={$ui("Zoom map in")}
                  title={$ui("Zoom map in")}
                  onclick={() => editor?.setZoom(Math.min(viewMaxZoom, editor.currentView().zoom + 1))}
                  ><Plus size={14} /></button>
              </div>
            {/if}
          {/snippet}
          {#snippet mapSurface()}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
            <div
              class="canvas"
              class:picking={picking || linkArming}
              class:panning={spacePanning || tool === "static"}
              tabindex="0"
              role="application"
              aria-label={$ui("Native vector map canvas")}>
              <div class="map-host" bind:this={host}></div>
              {#if editor && (!frame || frame.focusMode)}
                <MapViewControls
                  zoom={defaultView.zoom}
                  min={0}
                  max={viewMaxZoom}
                  onzoom={(zoom) => {
                    editor?.setZoom(zoom);
                  }}
                  onpan={(x, y) => editor?.panCardinal(x > 0 ? 1 : x < 0 ? -1 : 0, y > 0 ? 1 : y < 0 ? -1 : 0)} />
              {/if}
              {#if measureReadout}
                <div class="measure-readout" role="status">{measureReadout}</div>
              {/if}
              {#if busy}
                <div class="map-busy" role="status"><strong>{$ui("Loading…")}</strong></div>
              {/if}
            </div>
          {/snippet}
          {#if frame}
            {@render frame.editStage(mapSurface, mapNavigation, suspended)}
          {:else}
            {@render mapSurface()}
          {/if}
        </div>
      {/if}
    </div>
  </section>
{/if}

<style>
.feature-fields {
  display: grid;
  gap: 10px;
  margin: 0;
  padding: 0;
  min-width: 0;
  border: 0;
}

.native-vector-editor {
  container: map-editor / inline-size;
  display: flex;
  width: 100%;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  background: var(--canvas, #f7f6f2);
  color: var(--ink);
}

.native-vector-editor.view-loading {
  cursor: wait;
}
.native-vector-editor.view-loading :global(*) {
  cursor: wait !important;
}

/* keep header-actions for topbar */
.header-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
.header-actions button.icon-button:has(.link-label, .tool-label) {
  width: auto;
  padding-inline: 9px;
  gap: 6px;
  font-weight: 600;
}
@container map-editor (max-width: 860px) {
  .tool-label {
    display: none;
  }
  .header-actions button.icon-button:has(.tool-label) {
    padding-inline: 0;
    width: 34px;
  }
}
.map-mode-switch {
  display: inline-flex;
  margin-right: 2px;
  padding: 2px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 8px;
  background: var(--surface-muted, #f4f2ec);
}
.map-mode-switch button {
  padding: 5px 10px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft, #6c6b62);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
}
.map-mode-switch button:hover:not(:disabled) {
  color: var(--ink);
}
.map-mode-switch button.active {
  background: var(--surface, #fffefa);
  color: var(--ink);
  box-shadow: var(--shadow-sm, 0 1px 2px rgba(38, 42, 33, 0.06));
}
.map-mode-switch button:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.editor-body {
  display: grid;
  min-height: 0;
  flex: 1 1 auto;
  grid-template-columns: 44px var(--sidebar-width, 300px) 6px minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  background: var(--canvas, #f7f6f2);
}
.inline-zoom {
  display: flex;
  border-left: 1px solid var(--line, #ccd4d0);
  padding-left: 6px;
}
.inline-zoom button {
  display: flex;
  align-items: center;
  white-space: nowrap;
  font: inherit;
  background: transparent;
  color: inherit;
  cursor: pointer;
  padding: 6px;
  border: 0;
  border-radius: 5px;
}
.inline-zoom button:hover {
  background: color-mix(in srgb, currentColor 9%, transparent);
}
.focus-frame {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.editor-body.wide-frame {
  position: relative;
  --inspector-width: clamp(230px, 19cqw, 294px);
  padding-right: var(--inspector-width);
}
.feature-inspector {
  position: absolute;
  right: 0;
  top: 0;
  bottom: 0;
  width: var(--inspector-width);
  border-left: 1px solid var(--line, #e4e1d8);
  background: var(--surface);
  overflow: auto;
  box-sizing: border-box;
}
.target-summary {
  display: grid;
  gap: 7px;
  border-top: 1px solid var(--line, #e4e1d8);
  padding: 16px 14px;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.editor-body.studio {
  grid-template-columns: minmax(0, 1fr);
}
.editor-body.hide-panel {
  grid-template-columns: 44px minmax(0, 1fr);
}
.hide-panel .map-layers-panel,
.hide-panel .sidebar-resizer {
  display: none;
}
.sidebar-resizer {
  width: 6px;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: var(--line, #e4e1d8);
  cursor: col-resize;
}
.sidebar-resizer:hover,
.sidebar-resizer:focus-visible {
  background: var(--line-strong, #d9cdbd);
}

/* ───────── Map Layers Panel ───────── */
.map-layers-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  background: var(--surface, #fffefa);
  border-right: 1px solid var(--line, #e4e1d8);
  color: var(--ink);
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}

/* panel header - like CollectionPane */
.map-panel-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 14px 12px;
  border-bottom: 1px solid var(--line, #e4e1d8);
  background: var(--surface, #fffefa);
}
.map-panel-head-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.map-panel-head-copy .panel-kicker {
  color: var(--accent, #b4773f);
  font-weight: 800;
  font-size: 10px;
  line-height: 1;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.14em;
  text-transform: uppercase;
}
.map-panel-head-copy strong {
  color: var(--ink);
  font-weight: 650;
  font-size: 12px;
  line-height: 1.2;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.map-panel-subtitle {
  color: var(--ink-faint, #8c897f);
  font-size: 11px;
  line-height: 1.3;
}
.panel-icon-btn {
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  flex: 0 0 32px;
  padding: 0;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 8px;
  background: var(--surface, #fffefa);
  color: var(--ink-soft, #6c6b62);
  cursor: pointer;
}
.panel-icon-btn:hover:not(:disabled) {
  border-color: var(--line-strong, #d9cdbd);
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink);
}
.panel-icon-btn:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}

/* search */
.map-search-wrap {
  padding: 10px 12px 8px;
  border-bottom: 1px solid var(--line, #e4e1d8);
  background: var(--surface, #fffefa);
}
.map-search {
  position: relative;
}
.map-search > label {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 0 9px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 9px;
  background: var(--surface, #fffefa);
  color: var(--ink-faint);
  box-shadow: 0 1px 2px rgba(34, 40, 34, 0.04);
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}
.map-search:focus-within > label {
  border-color: var(--line-strong, #d9cdbd);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-soft, #c99965) 18%, transparent);
}
.map-search input {
  min-width: 0;
  width: 100%;
  padding: 9px 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.map-search input::placeholder {
  color: var(--ink-faint);
}
.search-clear {
  display: grid;
  width: 20px;
  height: 20px;
  place-items: center;
  flex: 0 0 20px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink-soft);
  font-size: 14px;
  line-height: 1;
  cursor: pointer;
}
.search-clear:hover {
  background: var(--line, #e4e1d8);
  color: var(--ink);
}
.map-search-results {
  position: absolute;
  z-index: 10;
  top: calc(100% + 6px);
  left: 0;
  right: 0;
  display: grid;
  gap: 2px;
  max-height: 260px;
  overflow: auto;
  padding: 6px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 10px;
  background: var(--surface, #fffefa);
  box-shadow: var(--shadow-md, 0 8px 24px rgba(38, 42, 33, 0.12));
}
.map-search-results button {
  display: grid;
  gap: 2px;
  padding: 8px 9px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.map-search-results button:hover,
.map-search-results button[aria-selected="true"] {
  background: var(--surface-muted, #f4f2ec);
}
.result-name {
  color: var(--ink);
  font-weight: 600;
  font-size: 11px;
  line-height: 1.2;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.result-meta {
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.2;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.search-empty {
  margin: 0;
  padding: 10px 8px;
  color: var(--ink-faint);
  font-size: 11px;
  text-align: center;
}

/* body */
.map-panel-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 0;
  padding-bottom: 12px;
  background: var(--surface, #fffefa);
}

/* section groups - mimic InspectorSection */
.map-section-group {
  border-bottom: 1px solid var(--line, #e4e1d8);
}
.map-section-group summary {
  display: flex;
  align-items: center;
  gap: 7px;
  min-height: 38px;
  padding: 0 12px;
  list-style: none;
  cursor: pointer;
  user-select: none;
  color: var(--ink-soft);
}
.map-section-group summary::-webkit-details-marker {
  display: none;
}
.map-section-group summary:hover {
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink);
}
.map-section-group summary :global(svg) {
  flex: 0 0 14px;
  transition: transform 0.16s ease;
  color: var(--ink-faint);
}
.map-section-group[open] summary :global(svg) {
  transform: rotate(90deg);
}
.map-section-group summary strong {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--ink-soft);
}
.map-section-group summary:hover strong {
  color: var(--ink);
}
.section-count {
  min-width: 20px;
  padding: 2px 6px;
  border-radius: 999px;
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink-faint);
  font-weight: 700;
  font-size: 9px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  text-align: center;
}
.map-section-group[open] .section-count {
  background: var(--accent-dark, #2f4e35);
  color: var(--on-accent);
}
.section-body {
  padding: 10px 12px 14px;
  display: grid;
  gap: 10px;
}
.section-note {
  margin: 0;
  color: var(--ink-faint);
  font-size: 11px;
  line-height: 1.45;
}
.empty-note {
  margin: 0;
  padding: 10px 11px;
  border: 1px dashed var(--line, #e4e1d8);
  border-radius: 8px;
  background: var(--surface-subtle, #f7f3ec);
  color: var(--ink-soft);
  font-size: 11px;
  line-height: 1.45;
  text-align: center;
}
.foot-note {
  margin: 8px 12px 0;
  padding-top: 10px;
  border-top: 1px solid var(--line, #e4e1d8);
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.45;
}

/* quick add row */
.quick-add-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
.quick-add-row .quiet-button.small,
.drawing-bar button.small,
.layer-book-create button.small,
.quick-add-row .ghost-btn.small {
  padding: 6px 9px;
  border-radius: 7px;
  font-weight: 650;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.quiet-button.small {
  border: 1px solid var(--line, #e4e1d8);
  background: var(--surface, #fffefa);
  color: var(--ink-soft);
  cursor: pointer;
}
.quiet-button.small:hover:not(:disabled) {
  border-color: var(--line-strong);
  background: var(--surface-muted);
  color: var(--ink);
}
.quiet-button.small:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.ghost-btn.small {
  border: 1px solid transparent;
  background: transparent;
  color: var(--ink-soft);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.ghost-btn.small:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
.ghost-btn.small.active {
  border-color: var(--line-strong);
  background: var(--accent-dark);
  color: var(--on-accent);
}
.primary-button.small {
  border: 1px solid var(--accent, #b4773f);
  background: var(--accent, #b4773f);
  color: var(--on-accent, #fffefa);
  cursor: pointer;
}
.primary-button.small:hover:not(:disabled) {
  filter: brightness(0.96);
}
.primary-button.small:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

/* snap config */
.snap-config {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 11px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 9px;
  background: var(--surface-subtle, #f7f3ec);
}
.snap-config label {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--ink-soft);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  cursor: pointer;
}
.snap-config small {
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.3;
}

.layer-book {
  display: grid;
  gap: 14px;
}
.layer-book-group {
  display: grid;
  gap: 6px;
}
.layer-book-head {
  display: flex;
  align-items: center;
  gap: 6px;
}
.layer-book-head strong {
  flex: 1;
  color: var(--ink-soft);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.layer-book-create {
  display: flex;
  gap: 6px;
  align-items: center;
}
.layer-book-create input {
  flex: 1;
  min-width: 0;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}

/* layer list */
.layer-list,
.raster-list {
  display: grid;
  gap: 6px;
}
.layer-card,
.raster-card {
  display: grid;
  gap: 0;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 10px;
  background: var(--surface, #fffefa);
  overflow: hidden;
  transition:
    border-color 0.15s,
    box-shadow 0.15s;
}
.layer-card:hover {
  border-color: var(--line-strong, #d9cdbd);
  box-shadow: 0 1px 6px rgba(38, 42, 33, 0.06);
}
.layer-card.active {
  border-color: var(--accent-soft, #c99965);
  box-shadow:
    0 0 0 2px color-mix(in srgb, var(--accent-soft) 22%, transparent),
    0 2px 10px rgba(38, 42, 33, 0.07);
}
.layer-card.locked {
  opacity: 0.92;
}
.layer-card.immutable {
  background: var(--surface-muted, #f4f2ec);
  border-style: dashed;
}
.layer-card-main,
.raster-card-main {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 4px 6px 4px 4px;
}
.drag-handle {
  display: grid;
  place-items: center;
  width: 16px;
  height: 28px;
  flex: 0 0 16px;
  color: var(--ink-faint);
  cursor: grab;
  border-radius: 4px;
}
.drag-handle:active {
  cursor: grabbing;
}
.layer-kind-icon,
.raster-icon {
  display: grid;
  place-items: center;
  width: 26px;
  height: 26px;
  flex: 0 0 26px;
  border-radius: 7px;
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink-soft);
}
.layer-card.active .layer-kind-icon {
  background: var(--accent-dark, #2f4e35);
  color: var(--on-accent);
}
.layer-name {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
  padding: 2px 4px;
  border: 0;
  background: transparent;
  text-align: left;
  cursor: pointer;
}
.layer-name-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--ink);
  font-weight: 600;
  font-size: 11px;
  line-height: 1.2;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.layer-card.active .layer-name-text {
  color: var(--ink);
}
.layer-meta {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--ink-faint);
  font-weight: 500;
  font-size: 10px;
  line-height: 1;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.layer-name input {
  width: 100%;
  padding: 6px 8px;
  border: 1px solid var(--line-strong, #d9cdbd);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  outline: 0;
}
.layer-name input:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-soft) 18%, transparent);
}
.layer-card-actions,
.raster-actions {
  display: flex;
  align-items: center;
  gap: 3px;
  flex: 0 0 auto;
}
.mini-icon {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink-soft);
  cursor: pointer;
}
.mini-icon:hover:not(:disabled) {
  border-color: var(--line-strong);
  background: var(--surface-muted);
  color: var(--ink);
}
.mini-icon.off {
  background: var(--surface-muted);
  color: var(--ink-faint);
  border-color: transparent;
}
.mini-icon.danger {
  color: var(--danger, #a14f42);
}
.mini-icon.danger:hover:not(:disabled) {
  background: var(--danger-bg, #fdf2ef);
  border-color: var(--danger-line, #e7c4bc);
  color: var(--danger);
}
.mini-icon:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.mini-icon.more-btn.active {
  border-color: var(--line-strong, #d9cdbd);
  background: var(--surface-muted, #f4f2ec);
  color: var(--ink);
}
.mini-icon.customize-btn.active {
  border-color: var(--accent-soft, #c99965);
  background: var(--accent-dark, #2f4e35);
  color: var(--on-accent);
}
.layer-menu {
  display: grid;
  gap: 2px;
  padding: 6px;
  border-top: 1px solid var(--line, #e4e1d8);
  background: var(--surface-subtle, #f7f3ec);
  animation: layer-menu-in 0.12s ease;
}
@keyframes layer-menu-in {
  from {
    opacity: 0;
    transform: translateY(-2px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
.layer-menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-soft);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  text-align: left;
  cursor: pointer;
}
.layer-menu-item:hover:not(:disabled) {
  background: var(--surface, #fffefa);
  color: var(--ink);
}
.layer-menu-item:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.layer-menu-separator {
  height: 1px;
  margin: 2px 0;
  background: var(--line, #e4e1d8);
}
.layer-menu-meta {
  padding: 6px 8px;
  color: var(--ink-faint);
  font-weight: 500;
  font-size: 9px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  text-align: center;
}
.layer-advanced {
  margin-top: 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 8px;
  overflow: hidden;
  background: var(--surface, #fffefa);
}
.layer-advanced summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 7px 9px;
  background: var(--surface-subtle, #f7f3ec);
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 9px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
  cursor: pointer;
  list-style: none;
}
.layer-advanced summary::-webkit-details-marker {
  display: none;
}
.layer-advanced[open] summary {
  border-bottom: 1px solid var(--line, #e4e1d8);
}
.layer-advanced summary:hover {
  color: var(--ink);
}
.layer-advanced .detail-grid {
  padding: 8px;
}
.layer-card-toolbar {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 6px 8px;
  border-top: 1px solid var(--line, #e4e1d8);
  background: var(--surface-subtle, #f7f3ec);
  overflow-x: auto;
}
.toolbar-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 5px 7px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 6px;
  background: var(--surface, #fffefa);
  color: var(--ink-soft);
  font-weight: 600;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  white-space: nowrap;
  cursor: pointer;
  flex: 0 0 auto;
}
.toolbar-btn:hover:not(:disabled) {
  border-color: var(--line-strong);
  background: var(--surface-muted);
  color: var(--ink);
}
.toolbar-btn.danger {
  color: var(--danger, #a14f42);
}
.toolbar-btn.danger:hover:not(:disabled) {
  background: var(--danger-bg);
  border-color: var(--danger-line);
}
.toolbar-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

/* layer detail */
.layer-customize {
  display: grid;
  gap: 10px;
  padding: 10px 11px 12px;
  border-top: 1px solid var(--accent-soft, #c99965);
  background: var(--accent-bg, #f2e4d2);
}
.opacity-group {
  display: grid;
  gap: 8px;
  padding-bottom: 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--accent-soft, #c99965) 40%, transparent);
}
.customize-label {
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 9px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.detail-range {
  display: grid;
  grid-template-columns: 60px 1fr 36px;
  align-items: center;
  gap: 8px;
  color: var(--ink-soft);
  font-weight: 600;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  text-transform: uppercase;
  letter-spacing: 0.06em;
}
.detail-range.small {
  grid-template-columns: 60px 1fr 36px;
}
.detail-range span {
  color: var(--ink-soft);
}
.detail-range em {
  color: var(--ink-faint);
  font-style: normal;
  font-variant-numeric: tabular-nums;
  text-align: right;
}
.detail-range input[type="range"] {
  width: 100%;
  accent-color: var(--accent, #b4773f);
}
.detail-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.detail-grid.compact {
  gap: 8px;
}
.detail-grid label {
  display: grid;
  gap: 4px;
  color: var(--ink-soft);
  font-weight: 600;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.detail-grid label span {
  color: var(--ink-faint);
  font-size: 10px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.detail-grid input[type="color"] {
  width: 100%;
  height: 32px;
  padding: 2px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  cursor: pointer;
}
.detail-grid input[type="number"],
.detail-grid input[type="text"],
.detail-grid select {
  --control-min-height: 30px;
  width: 100%;
  padding: 7px 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  outline: 0;
}
.detail-grid input:focus,
.detail-grid select:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-soft) 16%, transparent);
}
.range-with-value {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: center;
  gap: 6px;
}
.range-with-value small {
  color: var(--ink-faint);
  font-weight: 600;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  font-variant-numeric: tabular-nums;
  min-width: 32px;
  text-align: right;
}

/* raster */
.raster-card-main .raster-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--ink);
  font-weight: 600;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.calibrate-field {
  display: grid;
  gap: 6px;
}
.calibrate-field span {
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.calibrate-row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 6px;
}
.calibrate-row input {
  min-width: 0;
  padding: 7px 9px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.calibrate-row input:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-soft) 16%, transparent);
  outline: 0;
}

/* event / geometry / selection */
.event-control {
  display: grid;
  gap: 10px;
}
.event-control label {
  display: grid;
  gap: 4px;
}
.event-control label span {
  color: var(--ink-faint);
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.event-control select,
.event-control input {
  --control-min-height: 30px;
  width: 100%;
  padding: 7px 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.event-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}
.field-hint {
  margin: 0;
  color: var(--ink-faint);
  font-size: 10px;
  line-height: 1.4;
}
.sub-section {
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 8px;
  overflow: hidden;
  background: var(--surface, #fffefa);
}
.sub-section summary {
  padding: 8px 10px;
  background: var(--surface-subtle, #f7f3ec);
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
  cursor: pointer;
  list-style: none;
}
.sub-section summary::-webkit-details-marker {
  display: none;
}
.sub-section[open] summary {
  border-bottom: 1px solid var(--line, #e4e1d8);
}
.sub-section .detail-grid {
  padding: 10px;
}
.sub-section .quiet-button {
  margin: 0 10px 10px;
}
.field {
  display: grid;
  gap: 5px;
}
.field span {
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.field input,
.field select {
  --control-min-height: 32px;
  width: 100%;
  padding: 8px 9px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.field input:focus,
.field select:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-soft) 16%, transparent);
  outline: 0;
}
.selection-head {
  display: grid;
  gap: 4px;
  padding-bottom: 4px;
  border-bottom: 1px solid var(--line, #e4e1d8);
}
.selection-title {
  color: var(--ink);
  font-weight: 600;
  font-size: 12px;
  line-height: 1.2;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  overflow-wrap: anywhere;
}
.property-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface-subtle, #f7f3ec);
  font-size: 12px;
}
.property-row strong {
  color: var(--ink);
}
.property-editor {
  display: grid;
  grid-template-columns: 1fr 1fr auto;
  gap: 6px;
  padding: 10px;
}
.property-editor input {
  min-width: 0;
  padding: 7px 8px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 7px;
  background: var(--surface, #fffefa);
  color: var(--ink);
  font-weight: 500;
  font-size: 11px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
.linked-entity-card {
  display: grid;
  gap: 6px;
  padding: 10px 11px;
  border: 1px solid var(--line, #e4e1d8);
  border-radius: 9px;
  background: var(--surface-subtle, #f7f3ec);
}
.linked-entity-card strong {
  color: var(--ink-soft);
  font-weight: 700;
  font-size: 10px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.linked-name {
  color: var(--ink);
  font-weight: 600;
  font-size: 12px;
  font-family: var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}

/* canvas / stage remain dark */
.canvas {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  background: #0d1b2a;
}
:global(.live-frame) .canvas {
  overflow: hidden;
  background: var(--surface, #fffefa);
}
.map-host {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.map-host :global(.ol-viewport) {
  width: 100%;
  height: 100%;
}
.stage {
  position: relative;
  display: flex;
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  background: #0d1b2a;
}
.authored-stage {
  flex-direction: column;
}
.drawing-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 10px;
  padding: 8px 12px;
  flex-shrink: 0;
  min-height: 46px;
  background: var(--surface, #fffefa);
  border-bottom: 1px solid var(--line);
  color: var(--ink);
  font-size: 12px;
}
.drawing-bar span {
  overflow-wrap: anywhere;
  color: var(--ink-soft);
}
.drawing-bar label {
  display: flex;
  align-items: center;
  gap: 6px;
}
.drawing-bar input,
.drawing-bar select {
  --control-min-height: 28px;
  width: 150px;
  padding: 5px 7px;
  font: inherit;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 6px;
}
.drawing-bar .outline-error {
  color: var(--danger, #b63832);
  font-weight: 600;
}
.drawing-bar .quick-color input {
  cursor: pointer;
  width: 28px;
  height: 26px;
  padding: 1px;
}
.quick-color.mixed input {
  border-style: dashed;
}
.layer-swatch {
  display: inline-block;
  width: 11px;
  height: 11px;
  margin-right: 5px;
  border: 2px solid;
  border-radius: 3px;
  vertical-align: -1px;
}
.layer-card.shape-target {
  outline: 2px solid var(--theme-success-text, #175e65);
  background: var(--theme-success-bg, #deeee5);
}
.canvas.picking {
  outline: 2px solid var(--accent-soft, #c99965);
  outline-offset: -2px;
}
.canvas.panning,
.canvas.panning :global(.ol-viewport),
.canvas.panning :global(canvas) {
  cursor: grab;
}
.canvas.panning:active,
.canvas.panning:active :global(.ol-viewport),
.canvas.panning:active :global(canvas) {
  cursor: grabbing;
}
.map-busy {
  position: absolute;
  z-index: 3;
  inset: 0;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 0.3rem;
  pointer-events: none;
  color: #f7f0e5;
  text-align: center;
  text-shadow: 0 1px 8px rgb(0 0 0 / 75%);
}
.map-busy-opening {
  gap: 0.55rem;
  background: rgb(13 27 42 / 84%);
  backdrop-filter: blur(2px);
}
:global(.map-busy-spinner) {
  color: #e8dcc8;
  animation: map-busy-spin 0.9s linear infinite;
}
@keyframes map-busy-spin {
  to {
    transform: rotate(360deg);
  }
}
.map-busy strong {
  font: 600 1.05rem/1.3 inherit;
}
.map-busy span {
  color: #d9d0c3;
  font-size: 0.8rem;
}
.epoch-panel {
  position: absolute;
  z-index: 2;
  top: 10px;
  left: 10px;
  width: min(20rem, calc(100% - 20px));
}
.epoch-dirty-hint {
  position: absolute;
  top: calc(100% + 6px);
  left: 0;
  width: 100%;
  box-sizing: border-box;
  margin: 0;
  padding: 6px 8px;
  border: 1px solid rgb(201 169 110 / 55%);
  border-radius: 8px;
  background: rgb(27 40 34 / 92%);
  color: #f3d39a;
  font-size: 12px;
  line-height: 1.35;
  pointer-events: none;
}
.measure-readout {
  position: absolute;
  z-index: 2;
  top: 10px;
  left: 50%;
  transform: translateX(-50%);
  padding: 6px 10px;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 8px;
  background: rgb(27 40 34 / 92%);
  color: #f3d39a;
  font-size: 13px;
  font-weight: 700;
  pointer-events: none;
}
.navigation-notice {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 8px 14px;
  color: var(--ink);
  background: var(--surface-muted);
  border-bottom: 1px solid var(--line);
  font: 500 12px/1.45 system-ui;
}
.navigation-notice span {
  flex: 1 1 190px;
}
.navigation-notice button {
  font: inherit;
  font-weight: 650;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  padding: 6px 10px;
  cursor: pointer;
}
.navigation-notice button:hover {
  border-color: var(--accent);
}
.recovery-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 8px;
}
.hint,
.error {
  color: var(--ink-faint);
  line-height: 1.45;
  font-size: 11px;
}
.error {
  margin: 0;
  padding: 8px 16px;
  color: var(--danger, #a14f42);
  background: var(--danger-bg, #fdf2ef);
  border-bottom: 1px solid var(--danger-line, #e7c4bc);
}
button:focus-visible {
  outline: 2px solid var(--accent-soft, #c99965);
  outline-offset: 2px;
}
@container map-editor (max-width: 900px) {
  .editor-body:not(.studio) {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto auto minmax(0, 1fr);
  }
  .editor-body.hide-panel {
    grid-template-rows: auto minmax(0, 1fr);
  }
  .map-layers-panel {
    max-height: 42vh;
    border-right: 0;
    border-bottom: 1px solid var(--line);
  }
  .sidebar-resizer {
    display: none;
  }
  .event-grid {
    grid-template-columns: 1fr;
  }
}
@media (prefers-reduced-motion: reduce) {
  .native-vector-editor,
  .native-vector-editor * {
    transition: none !important;
    animation: none !important;
  }
}
</style>
