<script lang="ts">
import { displayLanguage } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import { onDestroy, onMount, tick, untrack } from "svelte";
import { confirmDialog, dialogState } from "$lib/dialogs.svelte";
import {
  Info,
  Layers,
  MapPin,
  Pencil,
  Route,
  PanelLeftOpen,
  PanelLeftClose,
  X,
  Undo2,
  Redo2,
  Save,
} from "@lucide/svelte";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import Map from "ol/Map.js";
import View from "ol/View.js";
import Feature from "ol/Feature.js";
import LineString from "ol/geom/LineString.js";
import MultiLineString from "ol/geom/MultiLineString.js";
import Point from "ol/geom/Point.js";
import Graticule from "ol/layer/Graticule.js";
import TileLayer from "ol/layer/Tile.js";
import VectorLayer from "ol/layer/Vector.js";
import VectorTileLayer from "ol/layer/VectorTile.js";
import VectorSource from "ol/source/Vector.js";
import VectorTileSource from "ol/source/VectorTile.js";
import XYZ from "ol/source/XYZ.js";
import { prefetchTiles, studioTileLoader } from "./tile-requests.ts";
import CircleStyle from "ol/style/Circle.js";
import Fill from "ol/style/Fill.js";
import Stroke from "ol/style/Stroke.js";
import Style from "ol/style/Style.js";
import Text from "ol/style/Text.js";
import Draw from "ol/interaction/Draw.js";
import { defaults as defaultInteractions } from "ol/interaction/defaults.js";
import GeoJSON from "ol/format/GeoJSON.js";
import { createXYZ } from "ol/tilegrid.js";
import { fromLonLat, toLonLat, transformExtent } from "ol/proj.js";
import "ol/ol.css";
import {
  project,
  ATLAS_STUDIO_PROGRESS_EVENT,
  type AtlasRenderCapabilities,
  type AtlasRenderRequest,
  type AtlasStudioInspectHit,
  type AtlasStudioProgress,
  type AtlasStudioSessionStatus,
  type AtlasStudioSurfaceSample,
  type MapPin as ProjectMapPin,
} from "$lib/project/client";
import type { MapLayerDefinition } from "../native-vector/types";
import EpochControl from "../native-vector/EpochControl.svelte";
import { formatEpoch } from "../native-vector/epoch-utils";
import MapViewControls from "../native-vector/MapViewControls.svelte";
import { previewPins, type LocationEdit, type ChangeLocation } from "../editor/location-commands";
import { drawnRegion } from "./drawn-region";
import MapLocationLinkPanel from "../native-vector/MapLocationLinkPanel.svelte";
import FindPlacePanel from "../physical/FindPlacePanel.svelte";
import RouteSuggestPanel from "../physical/RouteSuggestPanel.svelte";
import {
  existingRoutePolylines,
  routeEndpoints,
  routeFeatureFromSuggestion,
  routeGeometryFromSuggestion,
  toMicrodegrees,
} from "../physical/route-suggest.ts";
import type {
  AtlasRegionProposal,
  FindPlaceCandidate,
  FindPlaceQuery,
  FindPlaceResult,
  RouteSuggestion,
  RouteSuggestResult,
} from "$lib/project/types";
import {
  ATLAS_OROMETRY_FEATURE_KIND,
  isLoreBindableFeatureKind,
  PHYSICAL_LANDMASS_FEATURE_KIND,
  PHYSICAL_LAKE_FEATURE_KIND,
  PHYSICAL_PROVIDER,
  PHYSICAL_RIVER_FEATURE_KIND,
  type MapAnchor,
} from "../../../../packages/plugin-sdk/src/maps";
import {
  PHYSICAL_COORDINATE_SPACE,
  authoredToNormalized,
  normalizedToAuthored,
  wrapLongitude,
} from "../editor/coordinate-space";
import { bindMapLifecycle, type MapLifecycle } from "../openlayers/lifecycle";
import { createAtlasRenderCompletionTracker } from "./render-completion.ts";
import MapLayerVisibilityList from "../MapLayerVisibilityList.svelte";
import { ATLAS_DETAIL_ALGORITHM_VERSION, atlasStyleLabel, isAtlasLayerEnabledByDefault } from "./constants.ts";
import {
  coastVectorStyle,
  ORBITAL_MONTHS,
  contourVectorStyle,
  flowVectorStyle,
  lakeVectorStyle,
  riverVectorStyle,
  streamVectorStyle,
  TERRAIN_IMAGERY_STYLE_ID,
  TERRAIN_RELIEF_STYLE_ID,
  type TerrainVectorLayerId,
} from "./terrain-vectors.ts";
import {
  layerSelection,
  terrainLayers,
  toggleLayer,
  TERRAIN_SELECTION_VERSION,
  type LayerRow,
} from "./layer-selection.ts";
import type { StudioView, StudioApi, MapPoint } from "./studio-navigation";
import { mercatorHeight } from "./export-size.ts";
import AtlasOverlayPanel from "./AtlasOverlayPanel.svelte";
import { simplifyFreehandGeometry } from "../native-vector/geometry.ts";
import { daenaProperties, featureName, type VectorFeature } from "../native-vector/types.ts";
import {
  combineModeFromModifiers,
  combineSelection,
  displayLandmassGeometry,
  featureFromSelection,
  hoverCoversPoint,
  hoverIsRedundant,
  hoverPreviewFeature,
  invertSelection,
  occupiedGeometries,
  HOVER_PREVIEW_ID,
  LANDMASS_HOVER_DELAY_MS,
  previewFeature,
  selectionFromProposal,
  selectionMinusOccupied,
  withGeometry,
  type LandmassSelection,
} from "../physical/landmass-selection.ts";
import {
  overlayFamilyLabel,
  overlayFeaturesForLayer,
  overlayLayerFamily,
  overlayPlaceRole,
  type AtlasOverlayAuthoring,
  type OverlayDrawTool,
} from "./overlay-family.ts";

const VIEWER_ROLE_ALIASES: Record<string, string[]> = {
  ocean: ["ocean"],
  ice: ["ice"],
  lakes: ["lakes"],
  rivers: ["rivers"],
  coastlines: ["islands", "coastlines"],
  contours: ["bathymetric-contours", "contours"],
  "tectonic-plates": ["tectonic-plates"],
  "tectonic-boundaries": ["tectonic-boundaries"],
  "volcanic-centers": ["volcanic-centers"],
  watersheds: ["watersheds"],
};

let {
  mapId,
  mapName,
  focused = true,
  takePreviewLocation,
  resume,
  loading = $bindable(true),
  viewerLayers = [],
  linkEdits,
  changeLocation,
  overlayAuthoring: editorOverlays = null,
  stage = $bindable($ui("Opening Atlas Studio…")),
  onready,
}: {
  mapId: string;
  mapName?: string;
  focused?: boolean;
  takePreviewLocation?: (id: string) => [number, number] | null;
  viewerLayers?: Pick<MapLayerDefinition, "id" | "name" | "defaultVisible">[];
  linkEdits: LocationEdit[];
  changeLocation: ChangeLocation;
  overlayAuthoring?: AtlasOverlayAuthoring | null;
  stage?: string;
  loading?: boolean;
  resume?: StudioView;
  onready?: (api: StudioApi) => void;
} = $props();

const studioId = $props.id();
let studioRoot = $state<HTMLElement | null>(null);
let host = $state<HTMLDivElement | null>(null);
let session = $state<AtlasStudioSessionStatus | null>(null);
let capabilities = $state<AtlasRenderCapabilities | null>(null);
let error = $state("");
let stale = $state("");
let cursor = $state("—");

let styleId = $state(TERRAIN_IMAGERY_STYLE_ID);
let seasonMonth = $state(0);
let terrainRows = $state<LayerRow[]>([]);
let legacyTheme = $state(false);
const styleChoice = $derived(capabilities?.terrainStyles.find((style) => style.styleId === styleId));
const terrainStyle = $derived(legacyTheme ? undefined : styleChoice);
const visibleRoles = $derived(new Set(terrainRows.filter((row) => row.enabled).map((row) => row.id)));

// Preset visibility belongs to this view. Never dispatch map edits just to apply a preset.
let visibility = $state<Record<string, boolean>>({});
const overlayAuthoring = $derived.by((): AtlasOverlayAuthoring | null => {
  if (!editorOverlays) return null;
  return {
    ...editorOverlays,
    layers: editorOverlays.layers.map((layer) => ({
      ...layer,
      defaultVisible: visibility[layer.id] ?? layer.defaultVisible,
    })),
    setVisible: (id, visible) => {
      visibility[id] = visible;
    },
  };
});
let offsetYears = $state(0);
let timeKind = $state<"physical-offset-year" | "calendar-year">("physical-offset-year");
let authoredYear = $state(1);
let layers = $state<Array<{ id: string; name: string; enabled: boolean }>>([]);
let hits = $state<AtlasStudioInspectHit[]>([]);
type LocalSample = AtlasStudioSurfaceSample & { stream?: { order: number; accumulation: number; melt: boolean } };
let surface = $state<LocalSample | null>(null);
let sampleFailed = $state(false);
let picked = $state<{
  lng: number;
  lat: number;
  x: number;
  y: number;
  pixelX: number;
  pixelY: number;
  flip: boolean;
} | null>(null);
let placeModal = $state(false);
let guideOpen = $state(false);
let pickedSample = $state<{ lng: number; lat: number; surface: LocalSample } | null>(null);
let pickedHits = $state<AtlasStudioInspectHit[]>([]);
let modalSample = $state<{ lng: number; lat: number; surface: LocalSample } | null>(null);
let sampledPoint = $state<{ lng: number; lat: number } | null>(null);
let pinSeq = 0;
let inspectedZoom: number | undefined;
const modalSurface = $derived(modalSample?.surface ?? null);
const modalCoords = $derived(modalSample ? `${modalSample.lng.toFixed(4)}°, ${modalSample.lat.toFixed(4)}°` : "");

const TERRAIN_GUIDE = [
  {
    term: "Mean temperature",
    help: "Average over a full orbit. Longer months have more weight when the planet moves at different speeds along its orbit.",
  },
  {
    term: "Season",
    help: "Each month spans 30° of solar longitude. Month 1 centres on the northern spring equinox. Months 4 and 10 centre on opposite solstices. Local temperatures can peak later. Duration uses 24-hour days.",
  },
  {
    term: "Snow and sea ice",
    help: "End-of-month cover on the climate grid. Local slopes and melt change visible snow. The ice edge follows 50% ice cover. Sea ice thickness is volume per ocean area, including open leads.",
  },
  {
    term: "Ocean depth",
    help: "Imagery follows the seafloor from pale shelves through darker basins to the deepest trenches. The shoreline and island slopes follow the terrain at the chosen epoch.",
  },
  {
    term: "Sea temperature",
    help: "Estimated liquid temperature at the surface. The model uses the regional climate with a lower bound at the ocean’s freezing point. Grey marks unresolved water. Ice can hide the water underneath. Annual values weight each month by its duration.",
  },
  {
    term: "Ocean currents",
    get help() {
      return $ui(
        "Pale streamlines narrow in the direction of flow. Wider strokes mean faster currents, with mid-width at 0.05 m/s. Ice hides the lines. Inspect still reports resolved currents. Annual vectors can cancel.",
      );
    },
  },
  {
    term: "Drainage",
    help: "Stream density follows local runoff and relief. Mean runoff estimates liquid water supplied within the native cell per 24 hours over the orbit, including released glacier ice. Water from upstream rivers is excluded.",
  },
  {
    term: "Terrain and stream measurements",
    help: "Local relief is the largest height difference from a neighboring native cell. A summit is higher than every neighbor. Stream order counts branch mergers. Weight estimates contributing grid points at full runoff.",
  },
  {
    term: "Storms and hazards",
    help: "Storm genesis and passage density each use the highest annual value on this world as 100%. Earthquake and volcanic colors show a share of the hazard scale. These percentages do not predict the chance of an event.",
  },
  {
    term: "Lake outlets and meltwater",
    help: "Teal marks channels leaving overflowing lakes. Cyan marks reaches and small streams in cells where glacier ice melts. Closed basins drain inland. Pale crust marks dry salt flats.",
  },
  {
    term: "Wind",
    get help() {
      return $ui(
        "Gold streamlines taper downwind. Wider strokes mean stronger winds, with mid-width at 6 m/s. Annual vectors are weighted by month duration. Opposing winds can cancel.",
      );
    },
  },
  {
    term: "Monthly extremes",
    help: "The warmest and coldest monthly means over one orbit. Their timing depends on the planet and its oceans.",
  },
  {
    term: "Height correction",
    help: "How much the local surface height changes the temperature estimate relative to the surrounding climate cells. Air over the ocean uses sea level.",
  },
  { term: "Precipitation", help: "Rain and snow, measured as millimetres of water over one orbit." },
  {
    term: "P / PET",
    help: "Precipitation divided by potential evapotranspiration. A value below one means atmospheric demand exceeds precipitation. We omit this ratio when PET rounds to zero.",
  },
  {
    term: "Biome",
    help: "The map softens biome group boundaries with terrain detail. The Biome reading identifies the native cell. Grey marks unavailable data on thematic maps.",
  },
];

const FIELD_GUIDE: Array<{ term: string; help: string }> = [
  {
    get term() {
      return $ui("Solstice temperatures");
    },
    get help() {
      return $ui(
        "Temperature at the northern-summer and northern-winter solstices: two representative seasonal states, not a daily forecast.",
      );
    },
  },
  {
    get term() {
      return $ui("Annual range");
    },
    get help() {
      return $ui("How much the temperature typically swings across the year at this spot.");
    },
  },
  {
    get term() {
      return $ui("Freeze");
    },
    get help() {
      return $ui(
        "Permanent means the land stays below freezing all year; seasonal means it freezes for part of the year and thaws.",
      );
    },
  },
  {
    get term() {
      return $ui("Prevailing wind");
    },
    get help() {
      return $ui("The average wind direction and strength here. Think prevailing conditions, not today's weather.");
    },
  },
  {
    get term() {
      return $ui("Circulation");
    },
    get help() {
      return $ui("Which planet-scale air band sits overhead: Hadley (tropical), Ferrel (temperate), or polar.");
    },
  },
  {
    get term() {
      return $ui("Wind flow");
    },
    get help() {
      return $ui(
        "Converging means winds flow together here (air rises, often wetter); diverging means they spread apart (often drier); neutral is neither.",
      );
    },
  },
  {
    get term() {
      return $ui("Rainfall");
    },
    get help() {
      return $ui("Yearly precipitation, with the solstice split showing which season brings the rain.");
    },
  },
  {
    get term() {
      return $ui("Aridity");
    },
    get help() {
      return $ui("How much evaporative demand goes unmet by rain: humid, sub-humid, semi-arid, or arid land.");
    },
  },
  {
    get term() {
      return $ui("Biome");
    },
    get help() {
      return $ui(
        "A derived reading of temperature, rain, aridity, and elevation — an interpretation for worldbuilding, not painted decoration.",
      );
    },
  },
  {
    get term() {
      return $ui("Storms");
    },
    get help() {
      return $ui(
        "Storm climatology: where formation and tracks are plausible, and how exposed this spot is. It is not a forecast, and only materialized storms become world history.",
      );
    },
  },
  {
    get term() {
      return $ui("Elevation and surface");
    },
    get help() {
      return $ui("Height relative to the water surface, and whether this spot reads as ocean, lake, or land.");
    },
  },
];
let placeDialog = $state<HTMLDivElement | null>(null);
let placeOpener: HTMLElement | null = null;
let linking = $state(false);
let linkDraftChanged = $state(false);
let linkArming = $state(false);
let linkAnchor = $state<MapAnchor | null>(null);
let pickPanel = $state<HTMLDivElement | null>(null);
let placeHeading = $state<HTMLElement | null>(null);
let confirmCache = $state(false);
let showHelp = $state(false);
type SidebarPane = "layers" | "places" | "routes" | "draw" | "inspect";
let collapsed = $state(false);
let sidebarPane = $state<SidebarPane>("layers");
let sidebarBody = $state<HTMLDivElement>();
const sidebarPanes: Array<{ id: SidebarPane; label: string }> = $derived([
  { id: "layers", label: $ui("Layers") },
  { id: "places", label: $ui("Places") },
  { id: "routes", label: $ui("Routes") },
  { id: "draw", label: $ui("Draw") },
  { id: "inspect", label: $ui("Inspect") },
]);
let viewZoom = $state(1);
let worldMinZoom = $state(0);
let findPlaceResult = $state<FindPlaceResult | null>(null);
let findPlaceSelectedId = $state<number | null>(null);
let findPlaceSearching = $state(false);
let findPlaceError = $state("");
let routeResult = $state<RouteSuggestResult | null>(null);
let routeSelectedId = $state<number | null>(null);
let routeSearching = $state(false);
let routeError = $state("");
let routingArming = $state(false);
let routingStart = $state<[number, number] | null>(null);
let routingEnd = $state<[number, number] | null>(null);
let routeRequest = 0;
let placeRequest = 0;
let unlisten: UnlistenFn | undefined;
let map: Map | null = null;
let tileSource: XYZ | null = null;
let tileRequests = new AbortController();
let prefetchRequests = new AbortController();
function stopPrefetch() {
  if (prefetchTimer) clearTimeout(prefetchTimer);
  prefetchRequests.abort();
  prefetchRequests = new AbortController();
}
type TerrainVectorSource = VectorTileSource<Feature>;
type TerrainVectorLayer = VectorTileLayer<TerrainVectorSource>;
let iceSource: TerrainVectorSource | null = null;
let currentSource: TerrainVectorSource | null = null;
let currentLayer: TerrainVectorLayer | null = null;
let windSource: TerrainVectorSource | null = null;
let iceLayer: TerrainVectorLayer | null = null;
let windLayer: TerrainVectorLayer | null = null;
let coastSource: TerrainVectorSource | null = null;
let coastLayer: TerrainVectorLayer | null = null;
let riverSource: TerrainVectorSource | null = null;
let riverLayer: TerrainVectorLayer | null = null;
let streamSource: TerrainVectorSource | null = null;
let streamLayer: TerrainVectorLayer | null = null;
let lakeSource: TerrainVectorSource | null = null;
let lakeLayer: TerrainVectorLayer | null = null;
let contourSource: TerrainVectorSource | null = null;
let contourLayer: TerrainVectorLayer | null = null;
let graticuleLayer: Graticule | null = null;
let findPlaceSource: VectorSource | null = null;
let findPlaceLayer: VectorLayer | null = null;
let namedWaterSource: VectorSource | null = null;
let namedWaterLayer: VectorLayer | null = null;
let namedWaterPins = $state<ProjectMapPin[]>([]);
let namedPlacePins = $state<ProjectMapPin[]>([]);
let routeSource: VectorSource | null = null;
let routeLayer: VectorLayer | null = null;
let overlaySource: VectorSource | null = null;
let overlayLayer: VectorLayer | null = null;
let landmassSource: VectorSource | null = null;
let landmassLayer: VectorLayer | null = null;
let overlayDraw: Draw | null = null;
let overlayTool = $state<OverlayDrawTool>("select");
let overlaySelectedId = $state<string | null>(null);
let overlayLinkSeedName = $state("");
let overlayLinkSeedRole = $state("");
let overlayDetectHint = $state("");
let overlayDetectBusy = $state(false);
let sketchStarted = $state(false);
let landmassSelection = $state<LandmassSelection | null>(null);
const activeOverlay = $derived(overlayAuthoring?.layers.find((layer) => layer.id === overlayAuthoring?.activeLayerId));
const drawableOverlayId = $derived(activeOverlay?.defaultVisible && !activeOverlay.locked ? activeOverlay.id : null);
const pending = $derived(
  sketchStarted
    ? "unfinished shape"
    : landmassSelection || overlayDetectBusy
      ? "landmass selection"
      : routingArming && routingStart
        ? "route start"
        : linkArming || (linking && linkDraftChanged)
          ? "location link draft"
          : null,
);
let landmassRequest = 0;
let overlaySyncing = false;
let overlayCreateName = $state("");
let includeOccupied = $state(false);
let landmassHover = $state<LandmassSelection | null>(null);
let landmassHoverTimer: ReturnType<typeof setTimeout> | undefined;
let landmassHoverRequest = 0;
let landGeometryCache: {
  mapId: string;
  epoch: number;
  generation: number;
  proposal: AtlasRegionProposal;
} | null = null;
let mapLifecycle: MapLifecycle | undefined;
let opening = false;
let reopenPending = false;
let debounce: ReturnType<typeof setTimeout> | undefined;
let inspectHover: ReturnType<typeof setTimeout> | undefined;
let inspectSeq = 0;
let statusTimer: ReturnType<typeof setInterval> | undefined;
let prefetchTimer: ReturnType<typeof setTimeout> | undefined;
let mounted = false;
const renderCompletion = createAtlasRenderCompletionTracker();
const overlayGeoJson = new GeoJSON({
  dataProjection: "EPSG:4326",
  featureProjection: "EPSG:3857",
});
const overlayGeoJsonOptions = {
  dataProjection: "EPSG:4326",
  featureProjection: "EPSG:3857",
} as const;

function deviceScale() {
  // CPU-rendered 2x tiles cost four times as much for a small interactive
  // sharpness gain. Static exports retain their requested detail.
  return 1;
}

function wrapLon(value: number) {
  return wrapLongitude(value);
}

function overviewZoom() {
  if (!host || !session) return 0;
  return Math.max(0, Math.log2(host.clientWidth / session.tileSize) - 1);
}

function fitWorldZoom() {
  if (!host || !session || !host.clientWidth || !host.clientHeight) return 0;
  return Math.min(session.maxZoom, Math.log2(Math.min(host.clientWidth, host.clientHeight) / session.tileSize));
}

function updateZoomLimit() {
  // Short split panes can be smaller than a single tile. OpenLayers can
  // shrink level zero on screen while the tile grid still starts at zero.
  const minimum = Math.min(0, Math.floor(fitWorldZoom()));
  if (minimum === worldMinZoom) return;
  worldMinZoom = minimum;
  map?.getView().setMinZoom(minimum);
}

function mapCenterLonLat(): [number, number] {
  const center = map?.getView().getCenter();
  return center ? (toLonLat(center) as [number, number]) : [0, 20];
}

function mapZoom() {
  return map?.getView().getZoom() ?? 0;
}

function mapLonLatExtent(): [number, number, number, number] {
  if (!map) return [-180, -85, 180, 85];
  const size = map.getSize();
  if (!size) return [-180, -85, 180, 85];
  return transformExtent(map.getView().calculateExtent(size), "EPSG:3857", "EPSG:4326") as [
    number,
    number,
    number,
    number,
  ];
}

function viewerLayerName(atlasLayerId: string): string | null {
  const aliases = VIEWER_ROLE_ALIASES[atlasLayerId];
  if (!aliases || viewerLayers.length === 0) return null;
  const matched = viewerLayers.find((layer) => aliases.includes(layer.id));
  return matched?.name ?? null;
}

function viewerLayerEnabled(atlasLayerId: string): boolean | null {
  const aliases = VIEWER_ROLE_ALIASES[atlasLayerId];
  if (!aliases || viewerLayers.length === 0) return null;
  const matched = viewerLayers.filter((layer) => aliases.includes(layer.id));
  if (matched.length === 0) return null;
  // Hidden physical-map layers should not disable Atlas defaults.
  return matched.some((layer) => layer.defaultVisible) ? true : null;
}

function prefersReducedMotion() {
  return typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

const STUDIO_DIAGNOSTICS: Record<string, { title: string; action: string }> = $derived({
  "atlas.studio.request.invalid": {
    title: $ui("This Atlas Studio request is not valid."),
    action: $ui("Refresh Atlas and use a supported style, epoch, and layer set."),
  },
  "atlas.studio.tile.invalid": {
    title: $ui("That map tile request is not valid."),
    action: $ui("Pan or zoom back into the supported range, then retry."),
  },
  "atlas.studio.resource-limit": {
    title: $ui("Atlas Studio is busy or at a resource limit."),
    action: $ui("Wait for visible tiles; a full queue is retryable and is not a sticky error."),
  },
  "atlas.studio.cancelled": {
    title: $ui("Atlas work was cancelled."),
    action: $ui("Refresh Atlas if the map is still open."),
  },
  "atlas.studio.unsupported": {
    title: $ui("Atlas Studio is not available for this map."),
    action: $ui("Enable Maps and open an accepted physical map."),
  },
  "atlas.studio.stale": {
    title: $ui("The project changed after this Atlas session."),
    action: $ui("Refresh Atlas to capture the current generation."),
  },
  "atlas.studio.expired": {
    title: $ui("This Atlas session expired."),
    action: $ui("Refresh Atlas to open a new session."),
  },
  "atlas.studio.tile.failed": {
    title: $ui("Atlas Studio failed to draw a tile."),
    action: $ui("Retry. If it continues, regenerate the disposable cache."),
  },
  "atlas.studio.protocol.denied": {
    title: $ui("Atlas Studio refused that tile request."),
    action: $ui("Refresh Atlas. Do not paste file paths into the map."),
  },
});

function explainStudioError(raw: string) {
  const code = raw.split(":")[0]?.trim() ?? "";
  const mapped = STUDIO_DIAGNOSTICS[code];
  if (mapped) return { code, ...mapped };
  return {
    code: code.startsWith("atlas.studio.") ? code : "atlas.studio.failed",
    title: raw || $ui("Atlas Studio could not complete that action."),
    action: $ui("Retry. If it continues, Refresh Atlas or regenerate the disposable cache."),
  };
}

function derivedExplanation(hit: AtlasStudioInspectHit) {
  if (hit.kind === PHYSICAL_LAKE_FEATURE_KIND || hit.kind === PHYSICAL_RIVER_FEATURE_KIND) {
    return $ui("Generated water at this epoch. Naming creates a Place; the geometry stays derived.");
  }
  if (hit.kind === PHYSICAL_LANDMASS_FEATURE_KIND) {
    return $ui("Generated land at this epoch. Naming creates a Place; the geometry stays derived.");
  }
  if (hit.kind === ATLAS_OROMETRY_FEATURE_KIND) {
    return $ui("Coarse-stable Atlas orometry. Naming creates a Place on the feature ID; the geometry stays derived.");
  }
  if (hit.kind === "derived-tributary") {
    return $ui(
      "Atlas-only derived drainage. It is not canonical Physical Map data and cannot be edited or promoted from Studio.",
    );
  }
  if (hit.derived) {
    return $ui("Presentation overlay from the captured Atlas snapshot. It is not a Physical Map edit.");
  }
  return $ui("Authored or semantic map feature from the captured project snapshot.");
}

function claimableHit(hit: AtlasStudioInspectHit) {
  return isLoreBindableFeatureKind(hit.kind);
}

function namedPlaceLabel(hit: AtlasStudioInspectHit) {
  const pin = namedPlacePins.find(
    (entry) => entry.featureId === hit.id || (entry.featureKind === hit.kind && entry.featureId === hit.id),
  );
  return pin?.label?.trim() || hit.label || hit.id;
}

function styleLabel(id: string) {
  return $ui(atlasStyleLabel(id));
}

function physicalLayerLabel(layer: { id: string; name: string }) {
  const customName = viewerLayerName(layer.id);
  return customName && customName !== layer.name ? customName : $ui(layer.name);
}

const selectedMonth = $derived(terrainStyle?.fixedMonth ?? seasonMonth);
const displayedStyle = $derived(
  session?.kind === "terrain" &&
    session.styleId === styleId &&
    epochReady() &&
    (session.seasonMonth ?? 0) === selectedMonth
    ? terrainStyle
    : undefined,
);
const legend = $derived(
  session?.seasonMonth ? (displayedStyle?.monthlyLegend ?? displayedStyle?.legend) : displayedStyle?.legend,
);
const legacyStyleChoices = $derived(
  capabilities?.styles.filter((id) => !capabilities?.terrainStyles.some((style) => style.styleId === id)) ?? [],
);
const styleGroups = $derived.by(() => {
  const choices = [
    ...(capabilities?.terrainStyles ?? []),
    ...legacyStyleChoices.map((styleId) => ({ styleId, maxZoom: capabilities?.studioMaxZoom })),
  ];
  const groups: Array<{ question: string; ids: string[]; styles: typeof choices }> = [
    { question: "What does the world look like?", ids: ["imagery", "relief", "political", "antique"], styles: [] },
    { question: "What shapes the land and water?", ids: ["geology", "biome", "hydrology", "bathymetry"], styles: [] },
    { question: "How does climate vary?", ids: ["temperature", "precipitation", "freeze", "aridity"], styles: [] },
    { question: "Where are the hazards?", ids: ["storms", "storm-tracks", "earthquake", "volcanic"], styles: [] },
  ];
  const other = { question: "Other styles", ids: [], styles: [] as typeof choices };
  for (const style of choices) {
    const name = style.styleId.replace(/^daena-atlas-/, "").replace(/-nh-(summer|winter)$/, "");
    const group = groups.find(({ ids }) => ids.includes(name)) ?? other;
    group.styles.push(style);
  }
  return [...groups, other].filter((group) => group.styles.length);
});
const viewSummary = $derived(
  [
    styleLabel(styleId),
    timeKind === "calendar-year" ? "Year " + authoredYear : formatEpoch(offsetYears),
    terrainStyle ? (selectedMonth ? "Month " + selectedMonth : "Annual") : "",
  ]
    .filter(Boolean)
    .join(" · "),
);
const emptyReasons: Record<string, string> = {
  "sea-temperature": "No ocean at this epoch",
  "ocean-currents": "No ocean at this epoch",
  coastlines: "No ocean coast at this epoch",
  lakes: "No lakes with water at this epoch",
  rivers: "No mapped rivers at this epoch",
  streams: "No land for streams at this epoch",
};
function terrainHint(id: string) {
  if (!epochReady()) return;
  if (session?.emptyTerrainLayers?.includes(id)) return emptyReasons[id];
  if (id === "streams" && viewZoom <= 7.99) return "Zoom to 8 for streams";
  if (id === "rivers") {
    const first = session?.firstRiverZoom;
    const level = rasterZoom(viewZoom);
    if (first != null && level < first) return "Zoom to " + first + " for rivers";
    if (level < 11) return "Minor tributaries at zoom 11";
  }
  if (id === "ice-edge") return "Only where ice cover crosses 50%";
  if (id === "ocean-currents") return $ui("Streamlines need open water and flow ≥ 0.001 m/s");
  if (id === "wind") return $ui("Streamlines need wind ≥ 0.1 m/s");
}
const studioLayerBook = $derived.by(() => {
  const terrain = Boolean(terrainStyle);
  type StudioLayer = {
    id: string;
    name: string;
    enabled: boolean;
    meta?: string;
    overlay?: boolean;
  };
  // Terrain tiles ignore every server-drawn layer, so their toggles would do nothing.
  const physical: StudioLayer[] = (terrain ? [] : layers).map((layer) => ({
    id: layer.id,
    name: layer.name,
    enabled: layer.enabled,
  }));
  const groups: Array<{ id: string; label: string; layers: StudioLayer[] }> = [
    {
      id: "overlays",
      label: "Overlays",
      layers:
        overlayAuthoring?.layers.map((layer) => ({
          id: layer.id,
          name: layer.name,
          enabled: layer.defaultVisible,
          meta: overlayFamilyLabel(overlayLayerFamily(layer)),
          overlay: true,
        })) ?? [],
    },
  ];
  if (terrain) {
    groups.push({
      id: "terrain",
      label: `Terrain · zoom ${terrainStyle?.maxZoom}`,
      layers: terrainRows.map((row) => ({ ...row, meta: terrainHint(row.id) })),
    });
  }
  if (physical.length > 0) groups.push({ id: "physical", label: "Physical", layers: physical });
  return groups;
});

function selectedLayers() {
  const overlays = overlayAuthoring?.layers.filter((layer) => layer.defaultVisible).map((layer) => layer.id) ?? [];
  return layerSelection(terrainStyle ? terrainRows : layers, overlays, Boolean(terrainStyle));
}

function selectStyle(id: string, explicitIds?: string[], legacy = false) {
  styleId = id;
  legacyTheme = Boolean(
    legacy &&
    styleChoice &&
    styleId !== TERRAIN_IMAGERY_STYLE_ID &&
    styleId !== TERRAIN_RELIEF_STYLE_ID &&
    !styleChoice.terrainOnly,
  );
  terrainRows = terrainStyle ? terrainLayers(terrainStyle, explicitIds) : [];
}

function studioRequest() {
  return {
    mapEntityId: mapId,
    offsetYears,
    algorithmVersion: ATLAS_DETAIL_ALGORITHM_VERSION,
    level: "standard" as const,
    variant: 0,
    styleId,
    ...selectedLayers(),
    ...(terrainStyle && selectedMonth ? { seasonMonth: selectedMonth } : {}),
    projection: "web-mercator",
    timeKind,
    authoredYear: timeKind === "calendar-year" ? authoredYear : null,
  };
}

function tileUrlAllowed(url: string, token: string) {
  if (url.includes("://") && /^https?:\/\//i.test(url) && !url.includes("atlas-studio.localhost")) {
    return false;
  }
  return url.includes(token) && (url.startsWith("atlas-studio:") || url.includes("atlas-studio.localhost"));
}

function toMicro(value: number) {
  return Math.round(value * 1_000_000);
}

function captureView(): StudioView {
  const target = pendingFocus?.point;
  return {
    camera:
      target && pendingFocus?.center
        ? { center: target, zoom: Math.max(4, mapZoom()) }
        : map
          ? { center: mapCenterLonLat(), zoom: mapZoom() }
          : resume?.camera,
    inspection: target ?? (picked ? [picked.lng, picked.lat] : undefined),
    settings: capabilities
      ? {
          styleId,
          legacy: legacyTheme,
          terrainIds: layerSelection(terrainRows, [], true).activeLayerIds,
          legacyIds: layers.filter((row) => row.enabled).map((row) => row.id),
          visibility: { ...visibility },
          seasonMonth,
          offsetYears,
          timeKind,
          authoredYear,
        }
      : resume?.settings,
  };
}

async function loadCapabilities() {
  const available = await project.atlasCapabilities(mapId);
  if (!mounted) return;
  capabilities = available;
  selectStyle(
    capabilities.styles.includes(TERRAIN_IMAGERY_STYLE_ID)
      ? TERRAIN_IMAGERY_STYLE_ID
      : capabilities.styles.includes(TERRAIN_RELIEF_STYLE_ID)
        ? TERRAIN_RELIEF_STYLE_ID
        : (capabilities.styles[0] ?? TERRAIN_IMAGERY_STYLE_ID),
  );
  if (capabilities.calendarBinding) {
    authoredYear = capabilities.calendarBinding.calendarReferenceYear;
  }
  layers = capabilities.layers
    .filter((layer) => layer.id !== "frame" && layer.role !== "vector")
    .map((layer) => ({
      id: layer.id,
      name: layer.name,
      enabled: viewerLayerEnabled(layer.id) ?? (layer.defaultVisible || isAtlasLayerEnabledByDefault(layer.id)),
    }));
  const settings = resume?.settings;
  if (settings) {
    if (capabilities.styles.includes(settings.styleId)) {
      selectStyle(settings.styleId, settings.terrainIds, settings.legacy);
      seasonMonth = settings.seasonMonth;
    }
    visibility = { ...settings.visibility };
    layers = layers.map((row) => ({ ...row, enabled: settings.legacyIds.includes(row.id) }));
    offsetYears = settings.offsetYears;
    if (capabilities.timeModes.includes(settings.timeKind)) {
      timeKind = settings.timeKind;
      authoredYear = settings.authoredYear;
    }
  }
}

function failSession(cause: unknown) {
  if (!mounted) return;
  renderCompletion.invalidate();
  loading = false;
  stage = "Atlas unavailable";
  error = cause instanceof Error ? cause.message : String(cause);
}

async function openSession() {
  if (!mounted) return;
  if (debounce) clearTimeout(debounce);
  debounce = undefined;
  if (opening) {
    reopenPending = true;
    return;
  }
  opening = true;
  renderCompletion.invalidate();
  reopenPending = false;
  loading = true;
  error = "";
  stale = "";
  hits = [];
  stage = $ui("Snapshotting…");
  try {
    if (!capabilities) await loadCapabilities();
    if (!mounted) return;
    const previous = session;

    const request = studioRequest();
    const next = await project.atlasStudioOpen(request, deviceScale());
    const current = studioRequest();
    if (
      !mounted ||
      reopenPending ||
      request.styleId !== styleId ||
      request.mapEntityId !== current.mapEntityId ||
      request.offsetYears !== current.offsetYears ||
      request.timeKind !== current.timeKind ||
      request.authoredYear !== current.authoredYear ||
      request.schemaVersion !== current.schemaVersion ||
      request.seasonMonth !== current.seasonMonth
    ) {
      void project.atlasStudioClose(next.sessionToken).catch(() => undefined);
      return;
    }
    // Re-sample the same point across months, including a pinned place.
    // A new epoch can move the shoreline or change the river id.
    const compare =
      previous?.kind === "terrain" &&
      next.kind === "terrain" &&
      previous.mapEntityId === next.mapEntityId &&
      previous.offsetYears === next.offsetYears &&
      (previous.styleId !== next.styleId ||
        (previous.seasonMonth ?? 0) !== (next.seasonMonth ?? 0) ||
        ["sea-temperature", "no-ice", "no-hillshade", "labels"].some(
          (id) => previous.activeLayerIds.includes(id) !== next.activeLayerIds.includes(id),
        ));
    const location = compare ? (picked ?? sampledPoint) : previous?.offsetYears === next.offsetYears ? picked : null;
    const pinned = Boolean(picked);
    ++inspectSeq;
    if (inspectHover) clearTimeout(inspectHover);
    surface = null;
    sampledPoint = null;
    pickedSample = null;
    pickedHits = [];
    hits = [];
    modalSample = null;
    placeModal = false;
    clearPicked();
    tileRequests.abort();
    tileRequests = new AbortController();
    stopPrefetch();
    session = next;
    if (request.offsetYears === offsetYears && offsetYears !== next.offsetYears) {
      clearFindPlace();
      clearRouting();
      offsetYears = next.offsetYears;
    }
    if (map && tileSource) {
      stage = $ui("Updating map…");
      applySessionView(next);
      syncTerrainVisibility();
      watchRenderCompletion(next, () => tileSource?.refresh());
    } else {
      stage = $ui("Mounting map…");
      mapLifecycle?.dispose();
      mapLifecycle = undefined;
      map = null;
      tileSource = null;
      riverSource?.dispose();
      streamSource?.dispose();
      iceSource?.dispose();
      windSource?.dispose();
      currentSource?.dispose();
      iceSource = windSource = currentSource = null;
      iceLayer = windLayer = currentLayer = null;
      coastSource?.dispose();
      lakeSource?.dispose();
      contourSource?.dispose();
      coastSource = null;
      coastLayer = null;
      riverSource = null;
      streamSource = null;
      streamLayer = null;
      riverLayer = null;
      lakeSource = null;
      lakeLayer = null;
      contourSource = null;
      contourLayer = null;
      graticuleLayer = null;
      findPlaceLayer = null;
      findPlaceSource = null;
      namedWaterLayer = null;
      namedWaterSource = null;
      routeLayer = null;
      routeSource = null;
      // The first session changes the sidebar and viewport together.
      // Measure the settled layout before OpenLayers chooses its first tiles.
      await tick();
      if (!mounted || reopenPending) return;
      updateZoomLimit();
      const overview = overviewZoom();
      const center: MapPoint = resume?.camera?.center ?? [0, 20];
      const zoom = Math.min(resume?.camera?.zoom ?? overview, next.maxZoom);
      mountMap(next, { center, zoom });
    }
    if (pendingFocus && map) applyFocus();
    else if (location) {
      if (pinned) setPicked(location.lng, location.lat, false);
      inspectAt(location.lng, location.lat, pinned);
    }
    if (previous && previous.sessionToken !== next.sessionToken) {
      void project.atlasStudioClose(previous.sessionToken).catch(() => undefined);
    }
    queueMicrotask(() => map?.updateSize());
  } catch (cause) {
    if (!reopenPending && !debounce) failSession(cause);
  } finally {
    opening = false;
    if (mounted && reopenPending) queueMicrotask(() => void openSession());
  }
}

function scheduleSession() {
  if (!mounted || !capabilities) return;
  if (debounce) clearTimeout(debounce);
  debounce = setTimeout(() => void openSession(), 300);
}

function syncTerrainVisibility() {
  const terrain = session?.kind === "terrain";
  iceLayer?.setVisible(Boolean(terrain && visibleRoles.has("ice-edge")));
  currentLayer?.setVisible(Boolean(terrain && visibleRoles.has("ocean-currents")));
  windLayer?.setVisible(Boolean(terrain && visibleRoles.has("wind")));
  coastLayer?.setVisible(Boolean(terrain && visibleRoles.has("coastlines")));
  riverLayer?.setVisible(Boolean(terrain && visibleRoles.has("rivers")));
  streamLayer?.setVisible(Boolean(terrain && visibleRoles.has("streams")));
  lakeLayer?.setVisible(Boolean(terrain && visibleRoles.has("lakes")));
  contourLayer?.setVisible(Boolean(terrain && visibleRoles.has("contours")));
  graticuleLayer?.setVisible(Boolean(terrain && visibleRoles.has("graticule")));
}

function zoomForResolution(resolution: number) {
  return map?.getView().getZoomForResolution(resolution) ?? 0;
}

function riverLabel(id: string) {
  if (!id || session?.kind === "terrain") return "";
  const pin = namedWaterPins.find((entry) => entry.featureId === id);
  return pin?.label?.trim() ?? "";
}

function syncTerrainStyles() {
  const relief = session?.styleId === TERRAIN_RELIEF_STYLE_ID;
  riverLayer?.setStyle(riverVectorStyle(relief, zoomForResolution, riverLabel));
  streamLayer?.setStyle(streamVectorStyle(relief, zoomForResolution));
  iceLayer?.setStyle(new Style({ stroke: new Stroke({ color: "#1a9bbd", width: 1.5 }) }));
  currentLayer?.setStyle(flowVectorStyle("#d3f6ff"));
  windLayer?.setStyle(flowVectorStyle("#edae4c"));
  coastLayer?.setStyle(coastVectorStyle());
  lakeLayer?.setStyle(lakeVectorStyle());
  contourLayer?.setStyle(contourVectorStyle(zoomForResolution));
}

function vectorUrlFunction(status: AtlasStudioSessionStatus, layer: TerrainVectorLayerId) {
  return (tileCoordinate: number[] | null) => {
    const template = status.vectorUrlTemplate;
    if (!template || status.kind !== "terrain" || !tileCoordinate) return undefined;
    const [z, x, y] = tileCoordinate;
    const width = 2 ** z;
    const wrappedX = ((x % width) + width) % width;
    const url = template
      .replace("{z}", String(z))
      .replace("{x}", String(wrappedX))
      .replace("{y}", String(y))
      .replace("{layer}", layer);
    return tileUrlAllowed(url, status.sessionToken) ? url : undefined;
  };
}

function makeVectorSource(status: AtlasStudioSessionStatus, layer: TerrainVectorLayerId): TerrainVectorSource {
  const source = new VectorTileSource<Feature>({
    format: new GeoJSON({ dataProjection: "EPSG:4326", featureProjection: "EPSG:3857" }),
    projection: "EPSG:3857",
    tileGrid: createXYZ({ minZoom: 0, maxZoom: status.maxZoom, tileSize: status.tileSize }),
    wrapX: true,
    transition: 0,
    overlaps: true,
    tileLoadFunction: studioTileLoader(tileRequests.signal, true),
  });
  source.setTileUrlFunction(vectorUrlFunction(status, layer));
  return source;
}

function bindVectorSource(
  current: TerrainVectorSource | null,
  status: AtlasStudioSessionStatus,
  layer: TerrainVectorLayerId,
): TerrainVectorSource {
  current?.dispose();
  return makeVectorSource(status, layer);
}

// A thematic boundary must keep the colours in its key, even at
// fractional zooms and when downsampling a high-DPI tile.
function interpolateRaster(status: AtlasStudioSessionStatus) {
  return (
    status.kind !== "terrain" || !capabilities?.terrainStyles.find((style) => style.styleId === status.styleId)?.legend
  );
}

function makeRasterSource(status: AtlasStudioSessionStatus) {
  return new XYZ({
    projection: "EPSG:3857",
    tileSize: status.tileSize,
    minZoom: 0,
    maxZoom: status.maxZoom,
    wrapX: true,
    interpolate: interpolateRaster(status),
    tileLoadFunction: studioTileLoader(tileRequests.signal, false),
  });
}

function applySessionView(status: AtlasStudioSessionStatus) {
  if (!map) return;
  const view = map.getView();
  view.setMaxZoom(status.maxZoom);
  const zoom = view.getZoom();
  if (zoom !== undefined && zoom > status.maxZoom) {
    view.setZoom(status.maxZoom);
    viewZoom = status.maxZoom;
  }
  // Use a fresh source identity to prevent stale interim parent tiles.
  const previous = tileSource;
  tileSource = makeRasterSource(status);
  configureTileSource(tileSource, status);
  const layer = map.getLayers().item(0);
  if (layer instanceof TileLayer) layer.setSource(tileSource);
  previous?.dispose();
  riverSource = bindVectorSource(riverSource, status, "rivers");
  streamSource = bindVectorSource(streamSource, status, "streams");
  iceSource = bindVectorSource(iceSource, status, "ice-edge");
  windSource = bindVectorSource(windSource, status, "wind");
  iceLayer?.setSource(iceSource);
  windLayer?.setSource(windSource);
  currentSource = bindVectorSource(currentSource, status, "ocean-currents");
  currentLayer?.setSource(currentSource);
  coastSource = bindVectorSource(coastSource, status, "coastline");
  lakeSource = bindVectorSource(lakeSource, status, "lakes");
  contourSource = bindVectorSource(contourSource, status, "contours");
  riverLayer?.setSource(riverSource);
  streamLayer?.setSource(streamSource);
  coastLayer?.setSource(coastSource);
  lakeLayer?.setSource(lakeSource);
  contourLayer?.setSource(contourSource);
  syncTerrainStyles();
  syncTerrainVisibility();
}

function configureTileSource(source: XYZ, status: AtlasStudioSessionStatus) {
  source.setTileUrlFunction((tileCoordinate) => {
    if (!tileCoordinate) return undefined;
    const [z, x, y] = tileCoordinate;
    const width = 2 ** z;
    const wrappedX = ((x % width) + width) % width;
    const url = status.tileUrlTemplate
      .replace("{z}", String(z))
      .replace("{x}", String(wrappedX))
      .replace("{y}", String(y));
    return tileUrlAllowed(url, status.sessionToken) ? url : undefined;
  });
}

function watchRenderCompletion(status: AtlasStudioSessionStatus, prepare: () => void = () => {}) {
  const target = map;
  if (!target) return;
  renderCompletion.watch(
    (complete) => target.once("rendercomplete", complete),
    () => {
      prepare();
      target.render();
    },
    () => session?.sessionToken === status.sessionToken,
    () => {
      loading = false;
      stage = $ui("Ready");
      schedulePrefetch(status);
    },
  );
}

let pendingFocus: { point: MapPoint; featureId?: string; center: boolean } | null = null;
let focusSequence = 0;

function focusLocation(point: MapPoint, featureId?: string) {
  clearPicked();
  pendingFocus = { point, featureId, center: true };
  if (map && !opening && !error) applyFocus();
}

function applyFocus() {
  if (!pendingFocus || !map || !session) return;
  const {
    point: [lng, lat],
    featureId,
    center,
  } = pendingFocus;
  const sequence = ++focusSequence;
  const token = session.sessionToken;
  const feature = featureId && overlayFeatureForHit(featureId);
  if (feature) {
    visibility[feature.properties.daena.layerId] = true;
    overlaySelectedId = feature.id;
    collapsed = false;
    sidebarPane = "draw";
  } else overlaySelectedId = null;
  if (center) {
    map.getView().cancelAnimations();
    map.getView().setCenter(pointOnView(lng, Math.max(-85, Math.min(85, lat))));
    setViewZoom(Math.max(4, mapZoom()));
  }
  // Wait for the new pixel transform before placing the spot popover.
  map.once("postrender", () => {
    if (!mounted || session?.sessionToken !== token || sequence !== focusSequence) return;
    pendingFocus = null;
    pickedSample = null;
    pickedHits = [];
    setPicked(lng, lat, false);
    inspectAt(lng, lat, true);
    if (center && focused) host?.focus({ preventScroll: true });
  });
  map.render();
}

function mountMap(status: AtlasStudioSessionStatus, initial?: { center: [number, number]; zoom: number }) {
  const container = host;
  if (!container) return;
  tileSource = makeRasterSource(status);
  configureTileSource(tileSource, status);
  const rivers = makeVectorSource(status, "rivers");
  const streams = makeVectorSource(status, "streams");
  const coasts = makeVectorSource(status, "coastline");
  const lakes = makeVectorSource(status, "lakes");
  const contours = makeVectorSource(status, "contours");
  riverSource = rivers;
  streamSource = streams;
  coastSource = coasts;
  lakeSource = lakes;
  contourSource = contours;
  const terrain = status.kind === "terrain";
  riverLayer = new VectorTileLayer({
    source: rivers,
    declutter: true,
    visible: terrain && visibleRoles.has("rivers"),
    zIndex: 5,
  });
  streamLayer = new VectorTileLayer({
    source: streams,
    visible: terrain && visibleRoles.has("streams"),
    // OpenLayers `minZoom` is exclusive; streams start at zoom 8.
    minZoom: 7.99,
    zIndex: 4.5,
  });
  iceSource = makeVectorSource(status, "ice-edge");
  currentSource = makeVectorSource(status, "ocean-currents");
  currentLayer = new VectorTileLayer({
    source: currentSource,
    visible: terrain && visibleRoles.has("ocean-currents"),
    zIndex: 5.3,
  });
  windSource = makeVectorSource(status, "wind");
  iceLayer = new VectorTileLayer({ source: iceSource, visible: terrain && visibleRoles.has("ice-edge"), zIndex: 5.2 });
  windLayer = new VectorTileLayer({ source: windSource, visible: terrain && visibleRoles.has("wind"), zIndex: 5.4 });
  coastLayer = new VectorTileLayer({
    source: coasts,
    visible: terrain && visibleRoles.has("coastlines"),
    zIndex: 4,
  });
  lakeLayer = new VectorTileLayer({
    source: lakes,
    visible: terrain && visibleRoles.has("lakes"),
    zIndex: 3,
  });
  contourLayer = new VectorTileLayer({
    source: contours,
    visible: terrain && visibleRoles.has("contours"),
    zIndex: 2,
  });
  syncTerrainStyles();
  graticuleLayer = new Graticule({
    strokeStyle: new Stroke({ color: "rgba(80, 88, 96, 0.55)", width: 1 }),
    showLabels: false,
    visible: terrain && visibleRoles.has("graticule"),
    wrapX: true,
    zIndex: 6,
  });
  try {
    map = new Map({
      target: container,
      layers: [
        new TileLayer({ source: tileSource, preload: 1 }),
        contourLayer,
        lakeLayer,
        coastLayer,
        streamLayer,
        riverLayer,
        graticuleLayer,
        iceLayer,
        windLayer,
        currentLayer,
        authoredOverlayLayer(),
        landmassSelectionLayer(),
        routeOverlayLayer(),
        findPlaceOverlayLayer(),
        namedWaterOverlayLayer(),
      ],
      view: new View({
        projection: "EPSG:3857",
        center: fromLonLat(initial ? [initial.center[0], Math.max(-85, Math.min(85, initial.center[1]))] : [0, 20]),
        zoom: initial?.zoom ?? overviewZoom(),
        minZoom: worldMinZoom,
        maxZoom: status.maxZoom,
        multiWorld: true,
        constrainOnlyCenter: true,
        constrainResolution: false,
      }),
      controls: [],
      interactions: defaultInteractions({ altShiftDragRotate: false, pinchRotate: false }),
    });
  } catch (cause) {
    failSession(cause);
    return;
  }
  syncOverlayDraw();
  map.on("pointermove", (event) => {
    const [longitude, latitude] = toLonLat(event.coordinate);
    cursor = `${longitude.toFixed(4)}°, ${latitude.toFixed(4)}°`;
    if (overlayTool === "landmass") {
      if (!event.dragging) scheduleLandmassHover(longitude, latitude);
    } else {
      clearLandmassHover();
      if (!picked) scheduleInspect(longitude, latitude);
    }
  });
  map.getViewport().addEventListener("pointerleave", () => clearLandmassHover());
  map.on("singleclick", (event) => {
    cancelPendingFocus();
    if (inspectHover) clearTimeout(inspectHover);
    if (
      dialogState.open ||
      (linking && !linkArming) ||
      overlayAuthoring?.busy ||
      overlayTool === "polygon" ||
      overlayTool === "freehand"
    )
      return;
    const [longitude, latitude] = toLonLat(event.coordinate);
    if (routingArming) {
      pickRoutingPoint(longitude, latitude);
      return;
    }
    if (linkArming) {
      openLinkPanel(longitude, latitude);
      inspectAt(longitude, latitude);
      return;
    }
    if (overlayTool === "landmass") {
      clearLandmassHover();
      const origin = event.originalEvent;
      void selectDetectedRegion(
        longitude,
        latitude,
        Boolean(origin && "shiftKey" in origin && origin.shiftKey),
        Boolean(origin && "altKey" in origin && origin.altKey),
      );
      return;
    }
    if (sidebarPane === "places" || sidebarPane === "routes") {
      const suggestionId = map?.forEachFeatureAtPixel(event.pixel, (feature) => feature.get("suggestionId"));
      if (sidebarPane === "routes" && typeof suggestionId === "number") {
        const suggestion = routeResult?.suggestions.find((item: RouteSuggestion) => item.id === suggestionId);
        if (suggestion) selectRoute(suggestion);
        return;
      }
      const candidateId = map?.forEachFeatureAtPixel(event.pixel, (feature) => feature.get("candidateId"));
      if (sidebarPane === "places" && typeof candidateId === "number") {
        const candidate = findPlaceResult?.candidates.find((item: FindPlaceCandidate) => item.id === candidateId);
        if (candidate) selectFindPlace(candidate);
        return;
      }
    }
    if (sidebarPane === "draw") {
      const regionId = map?.forEachFeatureAtPixel(event.pixel, (feature) => {
        const id = feature.getId();
        return typeof id === "string" && overlayFeatureForHit(id) ? id : null;
      });
      if (typeof regionId === "string") {
        const feature = overlayFeatureForHit(regionId);
        if (feature) overlayAuthoring?.setActiveLayer(feature.properties.daena.layerId);
        clearPicked();
        overlaySelectedId = regionId;
        return;
      }
    }
    overlaySelectedId = null;
    pickedSample = null;
    pickedHits = [];
    setPicked(longitude, latitude);
    inspectAt(longitude, latitude, true);
  });
  // A pinned readout can arrive before its vector tile. Recheck the
  // rendered segment after a zoom, layer toggle or session change.
  map.on("rendercomplete", () => {
    if (!picked || !pickedSample || !surface || session?.kind !== "terrain") return;
    if (pickedSample.lng !== picked.lng || pickedSample.lat !== picked.lat) return;
    const stream = visibleStream(picked.lng, picked.lat);
    const previous = pickedSample.surface.stream;
    if (
      stream?.order === previous?.order &&
      stream?.accumulation === previous?.accumulation &&
      stream?.melt === previous?.melt
    )
      return;
    pickedSample.surface.stream = stream;
    surface.stream = stream;
  });
  map.on("postrender", () => {
    if (picked) setPicked(picked.lng, picked.lat, false);
  });
  map.on("movestart", stopPrefetch);
  map.on("moveend", () => {
    if (!map) return;
    const zoom = mapZoom();
    if (viewZoom !== zoom) viewZoom = zoom;
    if (picked) {
      setPicked(picked.lng, picked.lat, false);
      if (inspectedZoom !== rasterZoom()) inspectAt(picked.lng, picked.lat, true);
    }
    if (session) schedulePrefetch(session);
  });
  const location = takePreviewLocation?.(mapId);
  if (!pendingFocus && location) pendingFocus = { point: location, center: true };
  if (!pendingFocus && resume?.inspection) pendingFocus = { point: resume.inspection, center: false };
  watchRenderCompletion(status, () => map?.updateSize());
  // OpenLayers can resize before our ResizeObserver runs. Use its previous
  // viewport so opening a panel keeps the selected point on the map without
  // pulling the user back to a point they deliberately panned away from.
  map.on("change:size", ({ oldValue }) => {
    const size = map?.getSize();
    if (!map || !picked || !oldValue || !size || size[0] < 32 || size[1] < 32) return;
    const { pixelX, pixelY, lng, lat } = picked;
    if (pixelX < 0 || pixelX > oldValue[0] || pixelY < 0 || pixelY > oldValue[1]) return;
    const x = pixelX + (size[0] - oldValue[0]) / 2;
    const y = pixelY + (size[1] - oldValue[1]) / 2;
    const safeX = Math.min(size[0] - 16, Math.max(16, x));
    const safeY = Math.min(size[1] - 16, Math.max(16, y));
    if (x !== safeX || y !== safeY) {
      map.getView().centerOn(pointOnView(lng, Math.max(-85, Math.min(85, lat))), size, [safeX, safeY]);
    }
  });
  mapLifecycle = bindMapLifecycle(map, container, updateZoomLimit);
  if (!opening) applyFocus();
}

function schedulePrefetch(status: AtlasStudioSessionStatus) {
  if (prefetchTimer) clearTimeout(prefetchTimer);
  prefetchTimer = setTimeout(() => prefetchRing(status), 200);
}

function prefetchRing(status: AtlasStudioSessionStatus) {
  if (!map || !session || session.sessionToken !== status.sessionToken) return;
  const z = Math.min(status.maxZoom, Math.max(0, rasterZoom()));
  const [west, south, east, north] = mapLonLatExtent();
  const n = 2 ** z;
  const lonToX = (lon: number) => Math.floor(((lon + 180) / 360) * n);
  const latToY = (lat: number) => {
    const sin = Math.sin((lat * Math.PI) / 180);
    const y = 0.5 - Math.log((1 + sin) / (1 - sin)) / (4 * Math.PI);
    return Math.floor(Math.min(n - 1, Math.max(0, y * n)));
  };
  const visibleMinX = lonToX(west);
  const visibleMaxX = lonToX(east);
  const visibleMinY = Math.max(0, latToY(north));
  const visibleMaxY = Math.min(n - 1, latToY(south));
  const ring = prefetchTiles(n, visibleMinX, visibleMaxX, visibleMinY, visibleMaxY);
  for (const [x, y] of ring) {
    const url = `${status.tileUrlTemplate.replace("{z}", String(z)).replace("{x}", String(x)).replace("{y}", String(y))}&priority=prefetch`;
    if (tileUrlAllowed(url, status.sessionToken))
      void fetch(url, { signal: prefetchRequests.signal }).catch(() => undefined);
  }
  if (!ring.length || ring.length === 8) return;
  const template = status.vectorUrlTemplate;
  if (!template || status.kind !== "terrain") return;
  const layers = [
    visibleRoles.has("rivers") ? "rivers" : "",
    visibleRoles.has("streams") ? "streams" : "",
    visibleRoles.has("ice-edge") ? "ice-edge" : "",
    visibleRoles.has("wind") ? "wind" : "",
    visibleRoles.has("ocean-currents") ? "ocean-currents" : "",
    visibleRoles.has("coastlines") ? "coastline" : "",
    visibleRoles.has("lakes") ? "lakes" : "",
    visibleRoles.has("contours") ? "contours" : "",
  ].filter((layer) => layer.length > 0);
  let requested = 0;
  for (const layer of layers) {
    for (const [wrapped, y] of ring) {
      const url = `${template
        .replace("{z}", String(z))
        .replace("{x}", String(wrapped))
        .replace("{y}", String(y))
        .replace("{layer}", layer)}?priority=prefetch`;
      if (!tileUrlAllowed(url, status.sessionToken)) continue;
      void fetch(url, { signal: prefetchRequests.signal }).catch(() => undefined);
      requested += 1;
      if (requested >= 8) return;
    }
  }
}

function isWorldOverviewView() {
  if (!map) return true;
  return mapZoom() <= overviewZoom() + 0.05;
}

function worldExportRequest(): AtlasRenderRequest {
  return {
    offsetYears,
    algorithmVersion: ATLAS_DETAIL_ALGORITHM_VERSION,
    level: "detailed",
    variant: 0,
    styleId,
    widthPx: 2048,
    heightPx: 1024,
    dpi: 72,
    format: "png",
    projection: "equirectangular",
    extent: {
      westLonMicro: -180_000_000,
      southLatMicro: -90_000_000,
      eastLonMicro: 180_000_000,
      northLatMicro: 90_000_000,
    },
    unlockAspect: false,
    ...(terrainStyle && selectedMonth ? { seasonMonth: selectedMonth } : {}),
    ...selectedLayers(),
    timeKind,
    authoredYear: timeKind === "calendar-year" ? authoredYear : null,
    bindingRevision: null,
  };
}

function currentViewExport(): AtlasRenderRequest | null {
  if (!map) return null;
  if (isWorldOverviewView()) return worldExportRequest();
  const [westDegrees, southDegrees, eastDegrees, northDegrees] = mapLonLatExtent();
  // A multi-world view can pan arbitrarily far past the first dateline.
  if (eastDegrees - westDegrees >= 360) return worldExportRequest();
  const west = toMicro(wrapLon(westDegrees));
  const east = toMicro(wrapLon(eastDegrees));
  const south = Math.max(-85_051_129, toMicro(southDegrees));
  const north = Math.min(85_051_129, toMicro(northDegrees));
  const widthPx = 2048;
  const extent = { westLonMicro: west, southLatMicro: south, eastLonMicro: east, northLatMicro: north };
  const heightPx = mercatorHeight(extent, widthPx);
  return {
    offsetYears,
    algorithmVersion: ATLAS_DETAIL_ALGORITHM_VERSION,
    level: "detailed",
    variant: 0,
    styleId,
    widthPx,
    heightPx,
    dpi: 72,
    format: "png",
    projection: "web-mercator",
    extent,
    ...(terrainStyle && selectedMonth ? { seasonMonth: selectedMonth } : {}),
    unlockAspect: true,
    ...selectedLayers(),
    timeKind,
    authoredYear: timeKind === "calendar-year" ? authoredYear : null,
    bindingRevision: null,
  };
}

async function regenerate() {
  error = "";
  confirmCache = false;
  loading = true;
  stage = $ui("Regenerating cache…");
  try {
    await project.atlasStudioRegenerateCache();
    await openSession();
  } catch (cause) {
    failSession(cause);
  }
}

function setViewZoom(next: number) {
  const zoom = Math.max(worldMinZoom, Math.min(session?.maxZoom ?? 8, next));
  viewZoom = zoom;
  if (!map) return;
  map.getView().setZoom(zoom);
}

function shiftMap(longitudeDegrees: number, latitudeDegrees = 0) {
  if (!map) return;
  const reduced = prefersReducedMotion();
  const current = mapCenterLonLat();
  const center: [number, number] = [
    wrapLon(current[0] + longitudeDegrees),
    Math.max(-85, Math.min(85, current[1] + latitudeDegrees)),
  ] as [number, number];
  if (reduced) map.getView().setCenter(fromLonLat(center));
  else map.getView().animate({ center: fromLonLat(center), duration: 250 });
}

function resetView() {
  if (!host || !session) return;
  updateZoomLimit();
  map?.getView().cancelAnimations();
  map?.getView().setCenter(fromLonLat([0, 0]));
  setViewZoom(fitWorldZoom());
}

function titleCase(value: string) {
  return value ? $ui(`${value[0].toUpperCase()}${value.slice(1)}`) : value;
}

function formatMetres(mm: number) {
  const metres = mm / 1000;
  const abs = Math.abs(metres);
  const text = abs >= 100 ? abs.toFixed(0) : abs.toFixed(1);
  return `${metres < 0 ? "−" : ""}${text} m`;
}

function formatElevation({ elevationMm, waterSurfaceMm, surface, terrainClimate }: AtlasStudioSurfaceSample) {
  const relative = elevationMm - waterSurfaceMm;
  const height = formatMetres(relative);
  if (
    surface === "ocean" ||
    surface === "lake" ||
    terrainClimate?.marine ||
    terrainClimate?.season?.seaIcePpm != null
  ) {
    return relative < 0 ? `${formatMetres(-relative)} below water` : `${height} at water`;
  }
  return relative < 0 ? $ui("{0} below water level", formatMetres(-relative)) : $ui("{0} above water", height);
}

function formatPrecipitation(sample: AtlasStudioSurfaceSample, legacyUnit = "mm/year") {
  return `${sample.precipitationMm.toLocaleString($displayLanguage)} ${sample.terrainClimate ? $ui("mm/orbit") : $ui(legacyUnit)}`;
}

function formatTemperature(centiC: number) {
  return `${(Math.abs(centiC) < 5 ? 0 : centiC / 100).toFixed(1)} °C`;
}

function riverUnits(milli: number) {
  return (milli / 1000).toLocaleString($displayLanguage, { maximumFractionDigits: 3 });
}

function flowReading(e: number, n: number, precision: number) {
  const speed = Math.hypot(e, n);
  if (speed < 10 ** -precision) return `Below ${10 ** -precision} m/s`;
  const bearing = Math.round((Math.atan2(e, n) * 180) / Math.PI + 360) % 360;
  return `${speed.toFixed(precision)} m/s toward ${bearing}°`;
}

function formatWind(eastMilli: number, northMilli: number) {
  const speed = Math.hypot(eastMilli, northMilli);
  const strength = speed < 400 ? "light" : speed < 1_200 ? "moderate" : "strong";
  return $ui("{0} east {1}, north {2}", strength, (eastMilli / 1000).toFixed(1), (northMilli / 1000).toFixed(1));
}

function formatAridity(ppm: number) {
  if (ppm < 200_000) return "humid";
  if (ppm < 500_000) return "sub-humid";
  if (ppm < 800_000) return "semi-arid";
  return "arid";
}

function formatDivergence(nanoPerS: number) {
  // Typical surface divergence is 1e-6 to 1e-5 s⁻¹, so the neutral band is ±1e-6 s⁻¹.
  const scaled = nanoPerS / 1_000;
  const label = scaled < -1 ? "Converging" : scaled > 1 ? "Diverging" : "Neutral";
  return `${label} (${scaled.toFixed(1)} ×10⁻⁶ s⁻¹)`;
}

function formatFreeze(value: AtlasStudioSurfaceSample["freeze"]) {
  if (value === "permanent") return "Permanent";
  if (value === "seasonal") return "Seasonal";
  return "None";
}

function formatShare(ppm: number) {
  return `${Math.round(ppm / 10_000)}%`;
}

function formatHazard(ppm: number) {
  if (ppm > 0 && ppm < 50) return "< 0.005%";
  return `${Number((ppm / 10_000).toFixed(2))}%`;
}

const SIDEBAR_MIN = 260;
const SIDEBAR_MAX = 560;
const SIDEBAR_DEFAULT = 312;
const SIDEBAR_STORAGE_KEY = "daena:atlas-sidebar-width";

function readSidebarWidth() {
  try {
    const raw = Number(localStorage.getItem(SIDEBAR_STORAGE_KEY));
    if (!Number.isFinite(raw) || raw <= 0) return SIDEBAR_DEFAULT;
    return Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Math.round(raw)));
  } catch {
    return SIDEBAR_DEFAULT;
  }
}

let sidebarWidth = $state(readSidebarWidth());
let paneWidth = $state(0);
const maxSidebarWidth = $derived(paneWidth > 690 ? Math.min(SIDEBAR_MAX, Math.floor(paneWidth * 0.45)) : SIDEBAR_MAX);
const shownSidebarWidth = $derived(Math.min(sidebarWidth, maxSidebarWidth));

function setSidebarWidth(next: number) {
  sidebarWidth = Math.min(maxSidebarWidth, Math.max(SIDEBAR_MIN, Math.round(next)));
  try {
    localStorage.setItem(SIDEBAR_STORAGE_KEY, String(sidebarWidth));
  } catch {
    /* ignore quota / private-mode failures */
  }
}

function startSidebarResize(event: PointerEvent) {
  const handle = event.currentTarget;
  if (!(handle instanceof HTMLElement) || event.button !== 0) return;
  event.preventDefault();
  handle.setPointerCapture(event.pointerId);
  const originX = event.clientX;
  const originWidth = shownSidebarWidth;
  const onMove = (move: PointerEvent) => {
    setSidebarWidth(originWidth + (move.clientX - originX));
  };
  const onUp = () => {
    handle.removeEventListener("pointermove", onMove);
    handle.removeEventListener("pointerup", onUp);
    handle.removeEventListener("pointercancel", onUp);
  };
  handle.addEventListener("pointermove", onMove);
  handle.addEventListener("pointerup", onUp);
  handle.addEventListener("pointercancel", onUp);
}

function onSidebarResizeKey(event: KeyboardEvent) {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  event.preventDefault();
  setSidebarWidth(shownSidebarWidth + (event.key === "ArrowRight" ? 16 : -16));
}

// The inspector should use the same detail as the visible XYZ tile.
// At fractional zoom OpenLayers chooses the closest grid resolution.
function rasterZoom(zoom = mapZoom()) {
  const view = map?.getView();
  if (!view || !tileSource) return Math.max(0, Math.floor(zoom));
  const resolution = view.getResolutionForZoom(zoom);
  return tileSource.getTileGridForProjection(view.getProjection()).getZForResolution(resolution, tileSource.zDirection);
}

function pointOnView(lng: number, lat: number) {
  const point = fromLonLat([lng, lat]);
  const view = map?.getView();
  const center = view?.getCenter();
  const extent = view?.getProjection().getExtent();
  if (center && extent) {
    const width = extent[2] - extent[0];
    point[0] += width * Math.round((center[0] - point[0]) / width);
  }
  return point;
}

// Hit-test the vector already painted by OpenLayers. No additional grid
// routing on hover, and clipped segments retain their source attributes.
function visibleStream(lng: number, lat: number): LocalSample["stream"] {
  if (!map || session?.kind !== "terrain" || !visibleRoles.has("streams") || mapZoom() <= 7.99) return;
  const pixel = map.getPixelFromCoordinate(pointOnView(lng, lat));
  if (!pixel) return;
  return map.forEachFeatureAtPixel(
    pixel,
    (feature) => {
      const order = Number(feature.get("order")),
        accumulation = Number(feature.get("accumulation"));
      if (!Number.isFinite(order) || !Number.isFinite(accumulation)) return;
      return { order, accumulation, melt: feature.get("source") === "glacier-melt" };
    },
    { layerFilter: (layer) => layer === streamLayer, hitTolerance: 3 },
  );
}

function inspectAt(lng: number, lat: number, pin = false) {
  const token = session?.sessionToken;
  if (!token || !map) return;
  const seq = ++inspectSeq;
  if (pin) {
    if (sampledPoint?.lng !== lng || sampledPoint.lat !== lat) {
      surface = null;
      sampledPoint = null;
      hits = [];
    }
    sampleFailed = false;
    if (inspectHover) clearTimeout(inspectHover);
    pinSeq = seq;
  }
  inspectedZoom = rasterZoom();
  void project
    .atlasStudioInspect(token, toMicro(lng), toMicro(lat), inspectedZoom)
    .then((next) => {
      if (seq !== inspectSeq) return;
      hits = next.hits;
      surface = { ...next.surface, stream: visibleStream(lng, lat) };
      sampledPoint = { lng, lat };
      if (seq === pinSeq) {
        pickedSample = { lng, lat, surface };
        pickedHits = next.hits;
      }
    })
    .catch(() => {
      if (seq !== inspectSeq) return;
      hits = [];
      surface = null;
      sampledPoint = null;
      if (seq === pinSeq) {
        pickedHits = [];
        pickedSample = null;
        sampleFailed = true;
      }
    });
}

function scheduleInspect(lng: number, lat: number) {
  if (inspectHover) clearTimeout(inspectHover);
  inspectHover = setTimeout(() => inspectAt(lng, lat), 240);
}

function setPicked(lng: number, lat: number, focus = true) {
  if (!map) return;
  const pixel = map.getPixelFromCoordinate(pointOnView(lng, Math.max(-85, Math.min(85, lat))));
  if (!pixel) return;
  const size = map.getSize() ?? [0, 0];
  const width = size[0] ?? 0;
  const height = size[1] ?? 0;
  const flip = pixel[0] > width / 2;
  const side = Math.min(300, width);
  const x = flip ? Math.min(width, Math.max(side, pixel[0])) : Math.max(0, Math.min(width - side, pixel[0]));
  const y = Math.min(Math.max(pixel[1], 110), Math.max(110, height - 110));
  if (
    picked?.lng !== lng ||
    picked.lat !== lat ||
    picked.x !== x ||
    picked.y !== y ||
    picked.flip !== flip ||
    picked.pixelX !== pixel[0] ||
    picked.pixelY !== pixel[1]
  ) {
    picked = { lng, lat, x, y, pixelX: pixel[0], pixelY: pixel[1], flip };
  }
  if (focus) void tick().then(() => pickPanel?.focus());
}

function cancelPendingFocus() {
  pendingFocus = null;
  ++focusSequence;
}

function clearPicked(focusMap = false) {
  if (picked) {
    ++inspectSeq;
    pickedSample = null;
    pickedHits = [];
    sampleFailed = false;
  }
  picked = null;
  if (focusMap) host?.focus();
}

function openPlaceDetails(viaOverlay: boolean) {
  placeOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  if (viaOverlay) {
    modalSample = pickedSample;
  } else if (surface && sampledPoint) {
    modalSample = { ...sampledPoint, surface };
  } else {
    modalSample = null;
  }
  placeModal = true;
  guideOpen = false;
  clearPicked(false);
  void tick().then(() => placeDialog?.focus());
}

function closePlaceDetails() {
  placeModal = false;
  guideOpen = false;
  const opener = placeOpener;
  placeOpener = null;
  if (opener?.isConnected) opener.focus();
}

function trapPlaceFocus(event: KeyboardEvent) {
  if (event.key === "Escape") {
    event.preventDefault();
    closePlaceDetails();
    return;
  }
  if (event.key !== "Tab" || !placeDialog) return;
  const focusable = [
    ...placeDialog.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ),
  ];
  if (focusable.length === 0) return;
  const index = focusable.indexOf(document.activeElement as HTMLElement);
  const next = event.shiftKey
    ? index <= 0
      ? focusable.length - 1
      : index - 1
    : index === focusable.length - 1
      ? 0
      : index + 1;
  event.preventDefault();
  focusable[next].focus();
}

function pointAnchorFor(lng: number, lat: number): MapAnchor {
  const [nx, ny] = authoredToNormalized(wrapLon(lng), lat, PHYSICAL_COORDINATE_SPACE);
  return { kind: "point", point: [nx, ny] };
}

function openLinkPanel(lng: number, lat: number) {
  cancelPendingFocus();
  linkAnchor = pointAnchorFor(lng, lat);
  linkArming = false;
  linkDraftChanged = false;
  linking = true;
  clearPicked(false);
}

function nameClaimHit(hit: AtlasStudioInspectHit) {
  const point = sampledPoint ?? picked;
  if (!point) return;
  overlayLinkSeedName = namedPlaceLabel(hit);
  overlayLinkSeedRole = hit.kind === ATLAS_OROMETRY_FEATURE_KIND ? hit.label?.trim() || "orometry" : "";
  const [nx, ny] = authoredToNormalized(wrapLon(point.lng), point.lat, PHYSICAL_COORDINATE_SPACE);
  linkAnchor = {
    kind: "provider-feature",
    provider: PHYSICAL_PROVIDER,
    featureKind: hit.kind,
    featureId: hit.id,
    fallbackPoint: [nx, ny],
  };
  linkArming = false;
  linkDraftChanged = false;
  linking = true;
  clearPicked(false);
}

function visibleHit(hit: AtlasStudioInspectHit) {
  return session?.kind !== "terrain" || hit.kind !== PHYSICAL_RIVER_FEATURE_KIND || visibleRoles.has("rivers");
}

function pickNameActions() {
  return pickedHits.filter(visibleHit).flatMap((hit) => {
    if (claimableHit(hit)) {
      const named = namedWaterPins.some((pin) => pin.featureKind === hit.kind && pin.featureId === hit.id);
      return [
        {
          label: named ? $ui("Rename {0}", namedPlaceLabel(hit)) : $ui("Name {0}", namedPlaceLabel(hit)),
          run: () => nameClaimHit(hit),
        },
      ];
    }
    if (overlayFeatureForHit(hit.id)) {
      const named = namedPlacePins.some((pin) => pin.featureId === hit.id);
      return [
        {
          label: named ? $ui("Rename {0}", namedPlaceLabel(hit)) : $ui("Place {0}", namedPlaceLabel(hit)),
          run: () => void nameOverlayFeature(hit.id),
        },
      ];
    }
    return [];
  });
}

function overlayFeatureForHit(id: string) {
  return overlayAuthoring?.features.find((feature) => feature.id === id) ?? null;
}

async function nameOverlayFeature(featureId: string) {
  const authoring = overlayAuthoring;
  const feature = overlayFeatureForHit(featureId);
  if (!authoring || !feature) return;
  if (authoring.busy || !(await finishTool()) || !mounted) return;
  if (authoring.dirty) {
    const confirmed = await confirmDialog({
      title: $ui("Save the map before linking a Place?"),
      message: $ui("The Place needs a saved region. This will save all completed map edits."),
      confirmLabel: $ui("Save and continue"),
    });
    if (!confirmed || !mounted) return;
    try {
      if (!(await authoring.save()) || !mounted) {
        overlayDetectHint = "Resolve the save problem before linking this region.";
        return;
      }
    } catch {
      overlayDetectHint = $ui("Save the overlay before creating a Place.");
      return;
    }
  }
  const positions = feature.geometry.coordinates.flat(Infinity) as number[];
  if (positions.length < 2) {
    overlayDetectHint = $ui("That region has no geometry to bind.");
    return;
  }
  const layer = authoring.layers.find((item) => item.id === feature.properties.daena.layerId);
  overlayLinkSeedName = featureName(feature) ?? "";
  overlayLinkSeedRole = overlayPlaceRole(layer ? overlayLayerFamily(layer) : "custom");
  const [nx, ny] = authoredToNormalized(wrapLon(positions[0]), positions[1], PHYSICAL_COORDINATE_SPACE);
  linkAnchor = {
    kind: "provider-feature",
    provider: PHYSICAL_PROVIDER,
    featureKind: "geojson-feature",
    featureId: feature.id,
    fallbackPoint: [nx, ny],
  };
  overlaySelectedId = feature.id;
  overlayTool = "select";
  overlayDetectHint = "";
  linkArming = false;
  linkDraftChanged = false;
  linking = true;
  clearPicked(false);
}

async function onPlaceLinked() {
  await syncNamedWater();
  const anchor = linkAnchor;
  if (anchor?.kind !== "provider-feature" || anchor.featureKind !== "geojson-feature") return;
  const pin = namedPlacePins.find((entry) => entry.featureId === anchor.featureId);
  const label = pin?.label?.trim();
  if (label) overlayAuthoring?.renameFeature(anchor.featureId, label);
}

function namedWaterOverlayLayer() {
  namedWaterSource = new VectorSource();
  namedWaterLayer = new VectorLayer({
    source: namedWaterSource,
    declutter: true,
    zIndex: 21,
    style: (feature) =>
      new Style({
        image: feature.get("cartographic")
          ? undefined
          : new CircleStyle({
              radius: 5,
              fill: new Fill({
                color:
                  feature.get("kind") === PHYSICAL_LANDMASS_FEATURE_KIND
                    ? "#d5ab6c"
                    : feature.get("kind") === ATLAS_OROMETRY_FEATURE_KIND
                      ? "#c4a882"
                      : "#7ec8e3",
              }),
              stroke: new Stroke({ color: "#1b2822", width: 1.2 }),
            }),
        text: new Text({
          text: String(feature.get("label") ?? ""),
          fill: new Fill({ color: "#edf2ec" }),
          stroke: new Stroke({ color: "#1b2822", width: 3 }),
          font: "700 12px system-ui",
          offsetY: feature.get("cartographic") ? -6 : -12,
          textAlign: feature.get("cartographic") ? "left" : "center",
          offsetX: feature.get("cartographic") ? 5 : 0,
        }),
      }),
  });
  void syncNamedWater();
  return namedWaterLayer;
}

$effect(() => {
  void linkEdits;
  if (mounted) untrack(() => void syncNamedWater());
});

let pinRequest = 0;
async function syncNamedWater() {
  const request = ++pinRequest;
  const token = session?.sessionToken;
  // The terrain snapshot already includes the names for this epoch.
  // Never leave old labels on screen while pin metadata is loading.
  namedWaterSource?.clear();
  if (namedWaterSource && session?.kind === "terrain" && visibleRoles.has("labels")) {
    for (const { id, text, point } of session.labels ?? []) {
      const feature = new Feature({
        geometry: new Point(fromLonLat(point.map((n) => n / 1e6))),
        label: text,
        cartographic: true,
      });
      feature.setId("label:" + id);
      namedWaterSource.addFeature(feature);
    }
  }
  const pins = previewPins(mapId, await project.listMapPins(mapId).catch(() => []), linkEdits);
  if (!mounted || request !== pinRequest || session?.sessionToken !== token) return;
  namedPlacePins = pins;
  namedWaterPins = pins.filter((pin) => isLoreBindableFeatureKind(pin.featureKind));
  if (!namedWaterSource || session?.kind === "terrain") return;
  for (const pin of namedWaterPins) {
    const anchor = pin.anchor as MapAnchor | undefined;
    const fallback =
      anchor?.kind === "provider-feature"
        ? anchor.fallbackPoint
        : pin.bounds[0] != null && pin.bounds[1] != null
          ? ([pin.bounds[0], pin.bounds[1]] as [number, number])
          : null;
    if (!fallback) continue;
    const [lng, lat] = normalizedToAuthored(fallback[0], fallback[1], PHYSICAL_COORDINATE_SPACE);
    const feature = new Feature({
      geometry: new Point(fromLonLat([lng, lat])),
      label: pin.label || pin.role,
      kind: pin.featureKind,
    });
    namedWaterSource.addFeature(feature);
  }
  riverLayer?.changed();
}

function closeLinkPanel(focusMap = false) {
  linkArming = false;
  linking = false;
  linkAnchor = null;
  overlayLinkSeedName = "";
  overlayLinkSeedRole = "";
  if (focusMap) host?.focus();
}

function resetTool() {
  clearOverlayDraw();
  if (overlayTool === "landmass" || landmassSelection || overlayDetectBusy) clearLandmassSelection();
  overlayTool = "select";
  overlayDetectHint = "";
  if (routingArming) clearRouting();
  linkArming = false;
  if (linking) closeLinkPanel();
}

async function finishTool() {
  if (pending) {
    const discard = await confirmDialog({
      title: "Discard the " + pending + "?",
      message: "Continue to finish this task or discard it to switch tools. Completed edits will stay on the map.",
      cancelLabel: "Continue editing",
      confirmLabel: "Discard",
      danger: true,
    });
    if (!discard || !mounted) return false;
  }
  resetTool();
  return true;
}

async function selectPane(next: SidebarPane) {
  if (sidebarPane === next) {
    collapsed = false;
    return true;
  }
  if (!(await finishTool())) return false;
  overlaySelectedId = null;
  sidebarPane = next;
  collapsed = false;
  if (sidebarBody) sidebarBody.scrollTop = 0;
  return true;
}

async function selectTool(next: OverlayDrawTool, hint: string) {
  if (next === overlayTool && !linkArming && !linking) return;
  if (!(await finishTool())) return;
  cancelPendingFocus();
  clearPicked();
  overlayTool = next;
  overlayDetectHint = hint;
  host?.focus({ preventScroll: true });
}

function onStudioKey(event: KeyboardEvent) {
  if (
    !focused ||
    event.defaultPrevented ||
    dialogState.open ||
    placeModal ||
    overlayAuthoring?.busy ||
    event.isComposing ||
    (event.target instanceof HTMLElement && event.target.closest("input, textarea, select, [contenteditable=true]"))
  )
    return;
  const key = event.key.toLowerCase();
  if ((event.metaKey || event.ctrlKey) && (key === "z" || key === "s")) {
    event.preventDefault();
    if (pending || (event.repeat && key === "s")) return;
    if (key === "s") {
      if (overlayAuthoring?.dirty) void overlayAuthoring.save();
    } else if (event.shiftKey) {
      if (overlayAuthoring?.canRedo) overlayAuthoring.redo();
    } else if (overlayAuthoring?.canUndo) overlayAuthoring.undo();
  } else if (event.key === "Escape" && (overlayTool !== "select" || routingArming || linkArming || linking)) {
    event.preventDefault();
    void finishTool();
  }
}

function onViewportKey(event: KeyboardEvent) {
  if (!map || !focused || event.defaultPrevented || dialogState.open || overlayAuthoring?.busy) return;
  const reduced = prefersReducedMotion();
  const animate = !reduced;
  if (event.key === "ArrowLeft" || event.key === "ArrowRight" || event.key === "ArrowUp" || event.key === "ArrowDown") {
    event.preventDefault();
    const step = event.shiftKey ? 120 : 48;
    const dx = event.key === "ArrowLeft" ? -step : event.key === "ArrowRight" ? step : 0;
    const dy = event.key === "ArrowUp" ? -step : event.key === "ArrowDown" ? step : 0;
    const resolution = map.getView().getResolution() ?? 1;
    const center = map.getView().getCenter() ?? [0, 0];
    const next = [center[0] + dx * resolution, center[1] - dy * resolution];
    if (animate) map.getView().animate({ center: next, duration: 200 });
    else map.getView().setCenter(next);
  } else if (event.key === "+" || event.key === "=") {
    event.preventDefault();
    map.getView().animate({ zoom: mapZoom() + 1, duration: reduced ? 0 : 200 });
  } else if (event.key === "-" || event.key === "_") {
    event.preventDefault();
    map.getView().animate({ zoom: mapZoom() - 1, duration: reduced ? 0 : 200 });
  } else if (event.key === "0" || event.key === "Home") {
    event.preventDefault();
    resetView();
  } else if (event.key === "Enter") {
    event.preventDefault();
    if (overlayTool !== "select" || linkArming || linking) return;
    const center = mapCenterLonLat();
    if (routingArming) {
      if (!event.repeat) pickRoutingPoint(center[0], center[1]);
      return;
    }
    pickedSample = null;
    pickedHits = [];
    setPicked(center[0], center[1]);
    inspectAt(center[0], center[1], true);
  } else if (event.key === "Escape") {
    if (overlayTool !== "select" || routingArming || linkArming || linking) return;
    event.preventDefault();
    if (sidebarPane === "routes" && (routeSearching || routeResult || routeError)) {
      clearRouting();
      return;
    }
    if (overlaySelectedId) {
      overlaySelectedId = null;
      return;
    }
    clearPicked();
    hits = [];
  } else if (
    (event.key === "Delete" || event.key === "Backspace") &&
    sidebarPane === "draw" &&
    overlayTool === "select" &&
    !pending &&
    drawableOverlayId &&
    overlaySelectedId &&
    overlayFeatureForHit(overlaySelectedId)?.properties.daena.layerId === drawableOverlayId
  ) {
    event.preventDefault();
    overlayAuthoring?.deleteFeatures([overlaySelectedId]);
    overlaySelectedId = null;
  } else if (event.key === "?" || event.key.toLowerCase() === "h") {
    if (!event.metaKey && !event.ctrlKey) {
      event.preventDefault();
      toggleStudioHelp();
    }
  }
}

async function toggleStudioHelp() {
  if (sidebarPane !== "inspect" || collapsed) {
    if (!(await selectPane("inspect"))) return;
    showHelp = true;
  } else showHelp = !showHelp;
}

function navigateTabs(event: KeyboardEvent, current: SidebarPane) {
  const index = sidebarPanes.findIndex((pane) => pane.id === current);
  const count = sidebarPanes.length;
  const destinations: Record<string, number> = {
    ArrowRight: (index + 1) % count,
    ArrowLeft: (index + count - 1) % count,
    Home: 0,
    End: count - 1,
  };
  const next = destinations[event.key];
  if (next === undefined) return;
  event.preventDefault();
  const tab = studioRoot?.querySelectorAll<HTMLButtonElement>(".sidebar-tabs button")[next];
  tab?.focus();
}
function sidebarPaneBadge(id: SidebarPane) {
  if (id === "places") return findPlaceResult?.candidateCount ?? 0;
  if (id === "routes") return routeResult?.suggestionCount ?? 0;
  return 0;
}

function setOffsetYears(next: number) {
  offsetYears = next;
  changeTime();
}

function changeTime() {
  cancelPendingFocus();
  clearFindPlace();
  clearRouting();
  scheduleSession();
}

function hexToRgba(hex: string, alpha: number) {
  const raw = hex.replace("#", "");
  const value =
    raw.length === 3
      ? raw
          .split("")
          .map((part) => part + part)
          .join("")
      : raw;
  const n = Number.parseInt(value, 16);
  if (!Number.isFinite(n)) return `rgba(143, 111, 209, ${alpha})`;
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

function authoredOverlayStyle(feature: Feature) {
  const id = String(feature.getId() ?? "");
  const vector = overlayAuthoring?.features.find((item) => item.id === id);
  const book = overlayAuthoring?.layers ?? [];
  const index = book.findIndex((item) => item.id === vector?.properties.daena.layerId);
  const layer = book[index];
  const override = vector?.properties.daena.style ?? {};
  const fill = override.fill ?? layer?.style.fill ?? "#8f6fd1";
  const stroke = override.stroke ?? layer?.style.stroke ?? "#5e4893";
  const fillOpacity = (layer?.opacity ?? 1) * (override.fillOpacity ?? layer?.style.fillOpacity ?? 0.35);
  const strokeWidth = override.strokeWidth ?? layer?.style.strokeWidth ?? 1.5;
  const selected = id === overlaySelectedId;
  const outline = hexToRgba(stroke, override.strokeOpacity ?? layer?.style.strokeOpacity ?? 1);
  const name = session?.kind === "terrain" && !visibleRoles.has("labels") ? undefined : vector?.properties.daena.name;
  const paint = new Style({
    // The layer book is sorted top first, independent of feature insertion order.
    zIndex: index < 0 ? 0 : book.length - index,
    image: new CircleStyle({
      declutterMode: "none",
      radius: 3,
      fill: new Fill({ color: hexToRgba(fill, fillOpacity) }),
      stroke: new Stroke({ color: outline, width: strokeWidth }),
    }),
    fill: new Fill({ color: hexToRgba(fill, selected ? Math.min(1, fillOpacity + 0.18) : fillOpacity) }),
    stroke: new Stroke({
      color: selected ? "#f3d39a" : outline,
      width: selected ? Math.max(2.4, strokeWidth) : strokeWidth,
    }),
  });
  if (!name) return paint;
  // Match the print anchor once per feature, including multipart lines.
  const geometry = feature.getGeometry();
  if (!geometry || !("getFirstCoordinate" in geometry) || typeof geometry.getFirstCoordinate !== "function")
    return paint;
  return [
    paint,
    new Style({
      geometry: new Point(geometry.getFirstCoordinate()),
      zIndex: book.length + 1,
      text: new Text({
        text: name,
        font: "600 12px system-ui",
        offsetX: 5,
        offsetY: -6,
        textAlign: "left",
        fill: new Fill({ color: "#18222c" }),
        stroke: new Stroke({ color: "#faf8e7", width: 2 }),
      }),
    }),
  ];
}

// Match print's shortest longitudinal segments without changing saved coordinates.
// Keep polygon holes on the same copy of the world as their exterior.
function displayGeometry(geometry: VectorFeature["geometry"]): VectorFeature["geometry"] {
  function path(points: number[][], near = points[0]?.[0]) {
    return points.map((position) => {
      const lon = position[0];
      near = Math.abs(near - lon) <= 180 ? lon : lon + 360 * Math.round((near - lon) / 360);
      return near === lon ? position : [near, ...position.slice(1)];
    });
  }
  const polygon = (rings: number[][][]) => rings.map((ring) => path(ring, rings[0]?.[0]?.[0]));
  switch (geometry.type) {
    case "LineString":
      return { type: geometry.type, coordinates: path(geometry.coordinates) };
    case "MultiLineString":
      return { type: geometry.type, coordinates: geometry.coordinates.map((line) => path(line)) };
    case "Polygon":
      return { type: geometry.type, coordinates: polygon(geometry.coordinates) };
    case "MultiPolygon":
      return { type: geometry.type, coordinates: geometry.coordinates.map(polygon) };
    default:
      return geometry;
  }
}

function readOlOverlayFeature(feature: VectorFeature): Feature | null {
  try {
    const read = overlayGeoJson.readFeature(
      { type: "Feature", id: feature.id, geometry: displayGeometry(feature.geometry), properties: {} },
      overlayGeoJsonOptions,
    );
    const olFeature = (Array.isArray(read) ? read[0] : read) as Feature | undefined;
    if (!olFeature?.getGeometry()) return null;
    olFeature.setId(feature.id);
    return olFeature;
  } catch {
    return null;
  }
}

function paintOverlayFeature(feature: VectorFeature) {
  if (!overlaySource) return;
  const existing = overlaySource.getFeatureById(feature.id);
  if (existing) overlaySource.removeFeature(existing);
  const olFeature = readOlOverlayFeature(feature);
  if (olFeature) overlaySource.addFeature(olFeature);
  overlayLayer?.changed();
}

function authoredOverlayLayer() {
  overlaySource = new VectorSource();
  overlayLayer = new VectorLayer({
    source: overlaySource,
    declutter: true,
    zIndex: 10,
    style: (feature) => authoredOverlayStyle(feature as Feature),
  });
  syncAuthoredOverlays();
  return overlayLayer;
}

function syncAuthoredOverlays() {
  if (!overlaySource || overlaySyncing) return;
  overlaySyncing = true;
  overlaySource.clear();
  const authoring = overlayAuthoring;
  if (authoring) {
    for (const layer of authoring.layers) {
      if (!layer.defaultVisible) continue;
      for (const feature of overlayFeaturesForLayer(authoring.features, layer.id)) {
        const olFeature = readOlOverlayFeature(feature);
        if (olFeature) overlaySource.addFeature(olFeature);
      }
    }
  }
  overlaySyncing = false;
  overlayLayer?.changed();
}

function clearOverlayDraw() {
  overlayDraw?.abortDrawing();
  sketchStarted = false;
  if (overlayDraw && map) map.removeInteraction(overlayDraw);
  overlayDraw = null;
}

function vectorGeometryFromOl(feature: Feature): VectorFeature["geometry"] | null {
  const written = overlayGeoJson.writeFeatureObject(feature, overlayGeoJsonOptions);
  const geometry = written.geometry;
  if (
    !geometry ||
    (geometry.type !== "Polygon" && geometry.type !== "MultiPolygon" && geometry.type !== "LineString")
  ) {
    return null;
  }
  return geometry;
}

function commitDrawnFeature(olFeature: Feature) {
  const authoring = overlayAuthoring;
  const layerId = authoring?.activeLayerId;
  if (!authoring || !layerId || layerId !== drawableOverlayId || authoring.busy) {
    overlaySource?.removeFeature(olFeature);
    overlayDetectHint = $ui("Create an overlay first.");
    return;
  }
  let geometry = vectorGeometryFromOl(olFeature);
  if (!geometry) {
    overlaySource?.removeFeature(olFeature);
    overlayDetectHint = $ui("Could not keep that shape.");
    return;
  }
  if (overlayTool === "freehand") {
    const simplified = simplifyFreehandGeometry(geometry, mapZoom());
    if ("error" in simplified) {
      overlaySource?.removeFeature(olFeature);
      overlayDetectHint =
        simplified.error === "vector.limit.exceeded"
          ? $ui("That drawing is too detailed.")
          : $ui("Could not close that shape.");
      return;
    }
    geometry = simplified;
  }
  if (geometry.type !== "Polygon" && geometry.type !== "MultiPolygon") {
    overlaySource?.removeFeature(olFeature);
    overlayDetectHint = $ui("Could not close that shape.");
    return;
  }
  const region = drawnRegion(geometry);
  if (!region) {
    overlaySource?.removeFeature(olFeature);
    overlayDetectHint = $ui(
      "Region not added. Draw a smaller shape spanning at most 180° of longitude, or draw each side of the antimeridian separately.",
    );
    return;
  }
  const feature: VectorFeature = {
    type: "Feature",
    id: crypto.randomUUID(),
    properties: daenaProperties(layerId, "region", null),
    geometry: region,
  };
  overlaySource?.removeFeature(olFeature);
  overlaySelectedId = feature.id;
  overlayTool = "select";
  overlayDetectHint = $ui("Region added. Save the map to keep it.");
  authoring.addFeature(feature);
  paintOverlayFeature(feature);
}

function syncOverlayDraw() {
  clearOverlayDraw();
  if (!map || !overlaySource || (overlayTool !== "freehand" && overlayTool !== "polygon")) return;
  if (!drawableOverlayId) {
    overlayTool = "select";
    overlayDetectHint = "";
    return;
  }
  overlayDraw = new Draw({
    stopClick: true,
    type: "Polygon",
    freehand: overlayTool === "freehand",
  });
  overlayDraw.on("drawstart", () => {
    overlayDetectHint = "";
    sketchStarted = true;
  });
  overlayDraw.on("drawabort", () => {
    sketchStarted = false;
  });
  overlayDraw.on("drawend", (event) => {
    sketchStarted = false;
    commitDrawnFeature(event.feature);
  });
  map.addInteraction(overlayDraw);
}

function landmassPreviewStyle(feature: { getId: () => unknown }) {
  const hover = String(feature.getId() ?? "") === HOVER_PREVIEW_ID;
  return new Style({
    fill: new Fill({ color: hover ? "rgba(243, 211, 154, 0.12)" : "rgba(243, 211, 154, 0.28)" }),
    stroke: new Stroke({ color: "#f3d39a", width: hover ? 1.5 : 2, lineDash: hover ? [4, 4] : [6, 4] }),
  });
}

function landmassSelectionLayer() {
  landmassSource = new VectorSource();
  landmassLayer = new VectorLayer({
    source: landmassSource,
    zIndex: 11,
    style: (feature) => landmassPreviewStyle(feature),
  });
  paintLandmassSelection();
  return landmassLayer;
}

function activeOccupiedGeometries() {
  const authoring = overlayAuthoring;
  const layerId = authoring?.activeLayerId;
  if (!authoring || !layerId) return [];
  return occupiedGeometries(overlayFeaturesForLayer(authoring.features, layerId));
}

function paintLandmassItem(selection: LandmassSelection, hover: boolean) {
  if (!landmassSource) return;
  const geometry = displayLandmassGeometry(selection, activeOccupiedGeometries(), includeOccupied);
  if (!geometry) return;
  const olFeature = readOlOverlayFeature(
    hover ? hoverPreviewFeature(withGeometry(selection, geometry)) : previewFeature(withGeometry(selection, geometry)),
  );
  if (olFeature) landmassSource.addFeature(olFeature);
}

function paintLandmassSelection() {
  if (!landmassSource) return;
  landmassSource.clear();
  if (landmassHover && !hoverIsRedundant(landmassHover, landmassSelection)) {
    paintLandmassItem(landmassHover, true);
  }
  if (landmassSelection) paintLandmassItem(landmassSelection, false);
  landmassLayer?.changed();
}

function clearLandmassHover() {
  landmassHoverRequest += 1;
  if (landmassHoverTimer) {
    clearTimeout(landmassHoverTimer);
    landmassHoverTimer = undefined;
  }
  if (!landmassHover) return;
  landmassHover = null;
  paintLandmassSelection();
}

function scheduleLandmassHover(longitude: number, latitude: number) {
  if (overlayTool !== "landmass" || overlayDetectBusy || !epochReady()) return;
  if (hoverCoversPoint(landmassHover, longitude, latitude)) return;
  if (hoverCoversPoint(landmassSelection, longitude, latitude)) {
    clearLandmassHover();
    return;
  }
  if (landmassHoverTimer) clearTimeout(landmassHoverTimer);
  landmassHoverTimer = setTimeout(() => void hoverLandmassAt(longitude, latitude), LANDMASS_HOVER_DELAY_MS);
}

async function hoverLandmassAt(longitude: number, latitude: number) {
  const token = session?.sessionToken;
  const epoch = offsetYears;
  const generation = session?.capturedContentGeneration;
  if (!token || overlayTool !== "landmass" || overlayDetectBusy || !epochReady() || generation == null) {
    return;
  }
  if (hoverCoversPoint(landmassHover, longitude, latitude)) return;
  const request = ++landmassHoverRequest;
  try {
    const proposal = await project.atlasStudioProposeRegion(token, toMicro(longitude), toMicro(latitude), "landmass");
    if (
      request !== landmassHoverRequest ||
      overlayTool !== "landmass" ||
      session?.sessionToken !== token ||
      offsetYears !== epoch ||
      session?.capturedContentGeneration !== generation ||
      !epochReady()
    ) {
      return;
    }
    const next = selectionFromProposal(proposal, epoch);
    landmassHover = hoverIsRedundant(next, landmassSelection) ? null : next;
    paintLandmassSelection();
  } catch {
    if (request !== landmassHoverRequest) return;
    clearLandmassHover();
  }
}

function clearLandmassSelection(hint = "") {
  landmassRequest += 1;
  overlayDetectBusy = false;
  landmassSelection = null;
  landGeometryCache = null;
  overlayDetectHint = hint;
  clearLandmassHover();
  paintLandmassSelection();
}

function commitLandmassSelection(layerId: string, subtractOccupied = false) {
  const authoring = overlayAuthoring;
  const selection = landmassSelection;
  if (!authoring || !selection) return;
  const prepared = subtractOccupied
    ? selectionMinusOccupied(selection, activeOccupiedGeometries(), includeOccupied)
    : { ok: true as const, selection };
  if (!prepared.ok) {
    overlayDetectHint = prepared.detail;
    return;
  }
  const feature = featureFromSelection(prepared.selection, layerId);
  overlaySelectedId = feature.id;
  authoring.addFeature(feature);
  paintOverlayFeature(feature);
  overlayTool = "select";
  overlayDetectHint = $ui("{0} added. Set its color, then save.", selection.label);
  landmassSelection = null;
  clearLandmassHover();
  paintLandmassSelection();
}

function createFromLandmassSelection() {
  const authoring = overlayAuthoring;
  if (!authoring || !landmassSelection) return;
  const layerId = authoring.createLayer(overlayCreateName);
  overlayCreateName = "";
  if (!layerId) {
    overlayDetectHint = $ui("Could not create overlay.");
    return;
  }
  commitLandmassSelection(layerId);
}

function addFromLandmassSelection() {
  const authoring = overlayAuthoring;
  const layerId = authoring?.activeLayerId;
  const layer = authoring?.layers.find((item) => item.id === layerId);
  if (!authoring || !layerId || !layer || layer.locked || !layer.defaultVisible) {
    overlayDetectHint = $ui("Create or select an unlocked overlay first.");
    return;
  }
  commitLandmassSelection(layerId, true);
}

function epochReady(): boolean {
  return Boolean(
    !error &&
    !stale &&
    session &&
    session.mapEntityId === mapId &&
    session.offsetYears === offsetYears &&
    session.timeKind === timeKind &&
    (timeKind !== "calendar-year" || session.authoredYear === authoredYear),
  );
}

async function invertLandmassSelection() {
  const selection = landmassSelection;
  const token = session?.sessionToken;
  const epoch = offsetYears;
  const generation = session?.capturedContentGeneration;
  if (!selection || !token || overlayDetectBusy) return;
  if (!epochReady() || generation == null) {
    overlayDetectHint = $ui("Wait for the epoch to finish updating.");
    return;
  }
  const request = ++landmassRequest;
  overlayDetectBusy = true;
  overlayDetectHint = $ui("Inverting selection…");
  try {
    let land =
      landGeometryCache?.mapId === mapId &&
      landGeometryCache.epoch === epoch &&
      landGeometryCache.generation === generation
        ? landGeometryCache.proposal
        : null;
    if (!land) {
      land = await project.atlasStudioProposeRegion(token, 0, 0, "land");
      if (
        request !== landmassRequest ||
        session?.sessionToken !== token ||
        offsetYears !== epoch ||
        session?.capturedContentGeneration !== generation ||
        !epochReady()
      ) {
        return;
      }
      landGeometryCache = { mapId, epoch, generation, proposal: land };
    }
    if (request !== landmassRequest) return;
    const next = invertSelection(selection, land);
    if (!next.ok) {
      overlayDetectHint = next.detail;
      return;
    }
    landmassSelection = next.selection;
    overlayDetectHint = next.selection ? $ui("Selection inverted over all land.") : $ui("Selection cleared.");
    paintLandmassSelection();
  } catch (cause) {
    if (request !== landmassRequest) return;
    overlayDetectHint = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (request === landmassRequest) overlayDetectBusy = false;
  }
}

async function selectDetectedRegion(longitude: number, latitude: number, shiftKey: boolean, altKey: boolean) {
  const token = session?.sessionToken;
  const epoch = offsetYears;
  const generation = session?.capturedContentGeneration;
  if (!token || overlayDetectBusy) return;
  if (!epochReady() || generation == null) {
    overlayDetectHint = $ui("Wait for the epoch to finish updating.");
    return;
  }
  const request = ++landmassRequest;
  overlayDetectBusy = true;
  overlayDetectHint = $ui("Selecting landmass…");
  try {
    const proposal = await project.atlasStudioProposeRegion(token, toMicro(longitude), toMicro(latitude), "landmass");
    if (
      request !== landmassRequest ||
      session?.sessionToken !== token ||
      offsetYears !== epoch ||
      session?.capturedContentGeneration !== generation ||
      !epochReady()
    ) {
      return;
    }
    const next = combineSelection(landmassSelection, proposal, epoch, combineModeFromModifiers(shiftKey, altKey));
    if (!next.ok) {
      overlayDetectHint = next.detail;
      return;
    }
    landmassSelection = next.selection;
    overlayDetectHint = next.selection
      ? $ui("Landmass selected. Shift-click adds, Alt-click subtracts.")
      : $ui("Selection cleared.");
    paintLandmassSelection();
  } catch (cause) {
    if (request !== landmassRequest) return;
    overlayDetectHint = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (request === landmassRequest) overlayDetectBusy = false;
  }
}

function candidatePoint(candidate: FindPlaceCandidate): [number, number] {
  return [candidate.longitudeMicrodegrees / 1_000_000, candidate.latitudeMicrodegrees / 1_000_000];
}

function findPlaceOverlayLayer() {
  findPlaceSource = new VectorSource();
  findPlaceLayer = new VectorLayer({
    source: findPlaceSource,
    zIndex: 20,
    style: (feature) => {
      const selected = feature.get("candidateId") === findPlaceSelectedId;
      return new Style({
        image: new CircleStyle({
          radius: selected ? 8 : 6,
          fill: new Fill({ color: selected ? "#e6b03c" : "#ec9c30" }),
          stroke: new Stroke({ color: "#1b2822", width: 1.5 }),
        }),
        text: new Text({
          text: String(feature.get("candidateId") ?? ""),
          fill: new Fill({ color: "#1b2822" }),
          font: "700 10px system-ui",
          offsetY: -12,
        }),
      });
    },
  });
  syncFindPlaceOverlay();
  return findPlaceLayer;
}

function syncFindPlaceOverlay() {
  findPlaceSource?.clear();
  if (!findPlaceSource || !findPlaceResult) return;
  for (const candidate of findPlaceResult.candidates) {
    const feature = new Feature({
      geometry: new Point(fromLonLat(candidatePoint(candidate))),
      candidateId: candidate.id,
    });
    findPlaceSource.addFeature(feature);
  }
  findPlaceLayer?.changed();
}

function clearFindPlace() {
  placeRequest++;
  findPlaceSearching = false;
  findPlaceResult = null;
  findPlaceSelectedId = null;
  findPlaceError = "";
  findPlaceSource?.clear();
}

function clearRouting() {
  routeRequest += 1;
  routingEnd = null;
  routingArming = false;
  routingStart = null;
  routeResult = null;
  routeSelectedId = null;
  routeError = "";
  routeSearching = false;
  syncRouteOverlay();
}

function armRouting() {
  if (routingArming) {
    void finishTool();
    return;
  }
  if (linkArming || linking) return;
  overlayTool = "select";
  overlayDetectHint = "";
  routeRequest += 1;
  routeSearching = false;
  cancelPendingFocus();
  routingArming = true;
  routingEnd = null;
  routingStart = null;
  routeResult = null;
  routeSelectedId = null;
  routeError = "";
  clearPicked();
  host?.focus();
}

function pickRoutingPoint(longitude: number, latitude: number) {
  if (!routingStart) {
    routingStart = [longitude, latitude];
    syncRouteOverlay();
    return;
  }
  const start = routingStart;
  routingArming = false;
  routingEnd = [longitude, latitude];
  void runSuggestRoutes(start, routingEnd);
}

function selectRoute(suggestion: RouteSuggestion) {
  routeSelectedId = suggestion.id;
  syncRouteOverlay();
}

function acceptRoute(suggestion: RouteSuggestion) {
  const authoring = overlayAuthoring;
  if (!authoring) {
    routeError = $ui("Open Atlas from the physical map editor to keep a road.");
    return;
  }
  const feature = routeFeatureFromSuggestion(suggestion, offsetYears, "");
  if (!feature) return;
  const error = authoring.addRoute(feature);
  if (error) {
    routeError = error;
    return;
  }
  clearRouting();
}

function routeLineGeometry(saved: VectorFeature["geometry"]) {
  const geometry = displayGeometry(saved);
  if (geometry.type === "LineString") {
    return new LineString(geometry.coordinates.map((point) => fromLonLat([point[0], point[1]])));
  }
  if (geometry.type === "MultiLineString") {
    return new MultiLineString(
      geometry.coordinates.map((line) => line.map((point) => fromLonLat([point[0], point[1]]))),
    );
  }
  return null;
}

function routeOverlayLayer() {
  routeSource = new VectorSource();
  routeLayer = new VectorLayer({
    source: routeSource,
    zIndex: 15,
    style: (feature) => {
      const point = feature.get("routePoint");
      if (point) {
        const start = point === "start";
        return new Style({
          image: new CircleStyle({
            radius: start ? 7 : 6,
            fill: new Fill({ color: start ? "#58c4a8" : "#e6b03c" }),
            stroke: new Stroke({ color: "#1b2822", width: 1.5 }),
          }),
        });
      }
      const suggestionId = feature.get("suggestionId");
      const selected = suggestionId === routeSelectedId;
      const accepted = feature.get("accepted") === true;
      if (accepted) {
        return new Style({
          stroke: new Stroke({ color: "#c4a574", width: 2.4, lineCap: "round", lineJoin: "round" }),
        });
      }
      const width = selected ? 4 : 2.2;
      return [
        new Style({
          stroke: new Stroke({
            color: "#1b2822",
            width: width + 2.4,
            lineCap: "round",
            lineJoin: "round",
          }),
        }),
        new Style({
          stroke: new Stroke({
            color: selected ? "#e6b03c" : "#8f7a4a",
            width,
            lineCap: "round",
            lineJoin: "round",
          }),
        }),
      ];
    },
  });
  syncRouteOverlay();
  return routeLayer;
}

function syncRouteOverlay() {
  routeSource?.clear();
  if (!routeSource) return;
  const hidden = new Set(overlayAuthoring?.layers.filter((layer) => !layer.defaultVisible).map((layer) => layer.id));
  // Routes in authored layers already use their layer's style, order and label.
  const authored = new Set(overlayAuthoring?.features.map((feature) => feature.id));
  for (const feature of overlayAuthoring?.routeFeatures ?? []) {
    if (authored.has(feature.id) || hidden.has(feature.properties.daena.layerId)) continue;
    const geometry = feature.geometry;
    const line = routeLineGeometry(geometry);
    if (!line) continue;
    const olFeature = new Feature({ geometry: line, accepted: true });
    olFeature.setId(feature.id);
    routeSource.addFeature(olFeature);
  }
  if (routeResult?.suggestions.length) {
    for (const suggestion of routeResult.suggestions) {
      const geometry = routeGeometryFromSuggestion(suggestion);
      if (!geometry) continue;
      const line = routeLineGeometry(geometry);
      if (!line) continue;
      const olFeature = new Feature({
        geometry: line,
        suggestionId: suggestion.id,
      });
      routeSource.addFeature(olFeature);
    }
    const selected =
      routeResult.suggestions.find((item: RouteSuggestion) => item.id === routeSelectedId) ??
      routeResult.suggestions[0];
    const ends = selected ? routeEndpoints(selected) : null;
    if (ends) {
      routeSource.addFeature(new Feature({ geometry: new Point(fromLonLat(ends.start)), routePoint: "start" }));
      routeSource.addFeature(new Feature({ geometry: new Point(fromLonLat(ends.end)), routePoint: "end" }));
    }
  } else if (routingStart) {
    routeSource.addFeature(new Feature({ geometry: new Point(fromLonLat(routingStart)), routePoint: "start" }));
    if (routingEnd)
      routeSource.addFeature(new Feature({ geometry: new Point(fromLonLat(routingEnd)), routePoint: "end" }));
  }
  routeLayer?.changed();
}

async function runSuggestRoutes(start: [number, number], end: [number, number]) {
  const generation = ++routeRequest;
  routeSearching = true;
  routeError = "";
  try {
    const [startLon, startLat] = toMicrodegrees(start[0], start[1]);
    const [endLon, endLat] = toMicrodegrees(end[0], end[1]);
    const next = await project.physicalSuggestRoutes(mapId, offsetYears, {
      startLongitudeMicrodegrees: startLon,
      startLatitudeMicrodegrees: startLat,
      endLongitudeMicrodegrees: endLon,
      endLatitudeMicrodegrees: endLat,
      existingRoutes: existingRoutePolylines(overlayAuthoring?.routeFeatures ?? []),
    });
    if (!mounted || generation !== routeRequest) return;
    routeResult = next;
    routeSelectedId = next.suggestions[0]?.id ?? null;
    syncRouteOverlay();
  } catch (cause) {
    if (!mounted || generation !== routeRequest) return;
    routeError = cause instanceof Error ? cause.message : String(cause);
    routeResult = null;
    routeSelectedId = null;
    syncRouteOverlay();
  } finally {
    if (generation === routeRequest) routeSearching = false;
  }
}

function selectFindPlace(candidate: FindPlaceCandidate) {
  if (!epochReady()) return;
  findPlaceSelectedId = candidate.id;
  findPlaceLayer?.changed();
  focusLocation(candidatePoint(candidate));
}

function pinFindPlace(candidate: FindPlaceCandidate) {
  if (!epochReady()) return;
  const [lng, lat] = candidatePoint(candidate);
  findPlaceSelectedId = candidate.id;
  findPlaceLayer?.changed();
  map?.getView().setCenter(pointOnView(lng, Math.max(-85, Math.min(85, lat))));
  openLinkPanel(lng, lat);
}

async function runFindPlace(query: FindPlaceQuery) {
  clearFindPlace();
  const generation = placeRequest;
  if (sidebarBody) sidebarBody.scrollTop = 0;
  findPlaceSearching = true;
  try {
    const compact = Object.fromEntries(
      Object.entries(query).filter(([, value]) => value !== null && value !== undefined),
    ) as FindPlaceQuery;
    const next = await project.physicalFindPlace(mapId, offsetYears, compact);
    if (!mounted || generation !== placeRequest) return;
    findPlaceResult = next;
    const first = next.candidates[0];
    syncFindPlaceOverlay();
    if (sidebarPane === "places" && !picked && !pending && !linking && first) selectFindPlace(first);
  } catch (cause) {
    if (!mounted || generation !== placeRequest) return;
    findPlaceError = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (generation === placeRequest) findPlaceSearching = false;
  }
}

async function applyPreset(id: string) {
  if (!id) return;
  const fields = await project.listFields(mapId);
  const current = fields.find((field) => field.namespace === "maps" && field.key === "atlasPresets");
  const presets = (current?.value as { presets?: Array<Record<string, unknown>> } | undefined)?.presets ?? [];
  const preset = presets.find((item) => item.id === id);
  if (!preset) return;
  const time = preset.time as { kind?: string; offsetYears?: number; authoredYear?: number } | undefined;
  if (time?.kind === "calendar-year" && typeof time.authoredYear === "number") {
    timeKind = "calendar-year";
    authoredYear = time.authoredYear;
  } else if (typeof time?.offsetYears === "number") {
    timeKind = "physical-offset-year";
    offsetYears = time.offsetYears;
  }
  cancelPendingFocus();
  const style = preset.style as { id?: string } | undefined;
  const ids = (preset.activeLayerIds as string[] | undefined) ?? [];
  const explicit = preset.layerSelectionVersion === TERRAIN_SELECTION_VERSION;
  selectStyle(style?.id ?? styleId, explicit ? ids : undefined, !explicit);
  seasonMonth = explicit ? Number(preset.seasonMonth ?? 0) : 0;
  if (!terrainStyle) layers = layers.map((layer) => ({ ...layer, enabled: ids.includes(layer.id) }));
  visibility = explicit
    ? Object.fromEntries((editorOverlays?.layers ?? []).map(({ id }) => [id, ids.includes(id)]))
    : {};
  clearFindPlace();
  clearRouting();
  await openSession();
}

onMount(() => {
  mounted = true;
  // WebKit can suspend the very first animation frame while the window
  // is occluded. Resume that render without replacing a valid session.
  const resumeRender = () => {
    if (document.hidden || !loading || !map || !session) return;
    map.updateSize();
    map.renderSync();
  };
  document.addEventListener("visibilitychange", resumeRender);
  void listen<AtlasStudioProgress>(ATLAS_STUDIO_PROGRESS_EVENT, (event) => {
    if (!mounted || !loading || event.payload.mapEntityId !== mapId) return;
    if (!opening && event.payload.sessionToken !== session?.sessionToken) return;
    stage = `${$ui(event.payload.stage)} · ${event.payload.completed}/${event.payload.total}`;
  })
    .then((fn) => {
      if (mounted) unlisten = fn;
      else fn();
    })
    .catch(() => {
      /* Session opening and retry work without progress events. */
    });
  // Only the poll that advances the generation carries refreshed labels.
  let polling = false;
  statusTimer = setInterval(() => {
    const token = session?.sessionToken;
    if (!token || polling || opening) return;
    polling = true;
    void project
      .atlasStudioStatus(token)
      .then((next) => {
        if (!mounted || opening || session?.sessionToken !== token) return;
        if (next.errorCode === "atlas.studio.stale") {
          stale = next.error ?? "The project changed after this Atlas session.";
        } else if (next.capturedContentGeneration > session.capturedContentGeneration) {
          session.capturedContentGeneration = next.capturedContentGeneration;
          session.labels = next.labels;
          session.hasLegacyConstraints = next.hasLegacyConstraints;
        }
      })
      .catch(() => undefined)
      .finally(() => {
        polling = false;
      });
  }, 2000);
  onready?.({
    capture: captureView,
    focus: focusLocation,
    updatePresets: (presets) => {
      if (capabilities) capabilities.presets = presets;
    },
    pendingTask: () => pending,
    finishTool,
    refresh: async () => {
      if (await finishTool()) void openSession();
    },
    requestRegenerate: async () => {
      if (!(await finishTool())) return;
      collapsed = false;
      confirmCache = true;
    },
    toggleHelp: () => toggleStudioHelp(),
    exportView: () => currentViewExport(),
  });
  void openSession();
  return () => document.removeEventListener("visibilitychange", resumeRender);
});

$effect(() => {
  overlayAuthoring?.layers.map((layer) => `${layer.id}:${layer.defaultVisible}`).join();
  overlayAuthoring?.features.map((feature) => feature.id).join();
  untrack(() => syncAuthoredOverlays());
});

$effect(() => {
  offsetYears;
  untrack(() => {
    if (landmassHover) clearLandmassHover();
    if (landmassSelection && landmassSelection.epochOffsetYears !== offsetYears) {
      clearLandmassSelection("Landmass selection cleared because the epoch changed.");
    }
  });
});

$effect(() => {
  mapId;
  session?.capturedContentGeneration;
  session?.sessionToken;
  untrack(() => {
    if (landmassSelection || landGeometryCache || landmassHover) {
      clearLandmassSelection("Landmass selection cleared because the map changed.");
    }
    void syncNamedWater();
  });
});

$effect(() => {
  overlaySelectedId;
  visibleRoles.has("labels");
  overlayAuthoring?.layers;
  overlayAuthoring?.features;
  untrack(() => overlayLayer?.changed());
});

$effect(() => {
  overlayAuthoring?.layers.map((layer) => layer.defaultVisible);
  overlayAuthoring?.features;
  overlayAuthoring?.routeFeatures.map((feature: VectorFeature) => feature.id).join();
  routeResult;
  routeSelectedId;
  routingStart;
  routingEnd;
  untrack(() => syncRouteOverlay());
});

$effect(() => {
  includeOccupied;
  overlayAuthoring?.activeLayerId;
  overlayAuthoring?.features;
  untrack(() => paintLandmassSelection());
});

$effect(() => {
  overlayTool;
  drawableOverlayId;
  untrack(() => {
    if (overlayTool !== "landmass") clearLandmassHover();
    syncOverlayDraw();
  });
});

$effect(() => {
  const node = studioRoot;
  if (!node) return;
  node.addEventListener("keydown", onStudioKey);
  return () => node.removeEventListener("keydown", onStudioKey);
});

$effect(() => {
  const node = host;
  if (!node) return;
  const handler = (event: KeyboardEvent) => onViewportKey(event);
  node.addEventListener("keydown", handler);
  return () => node.removeEventListener("keydown", handler);
});

onDestroy(() => {
  mounted = false;
  ++inspectSeq;
  tileRequests.abort();
  stopPrefetch();
  renderCompletion.invalidate();
  unlisten?.();
  if (debounce) clearTimeout(debounce);
  if (inspectHover) clearTimeout(inspectHover);
  if (statusTimer) clearInterval(statusTimer);
  if (prefetchTimer) clearTimeout(prefetchTimer);
  mapLifecycle?.dispose();
  mapLifecycle = undefined;
  clearOverlayDraw();
  streamSource?.dispose();
  streamSource = null;
  streamLayer = null;
  riverSource?.dispose();
  iceSource?.dispose();
  windSource?.dispose();
  currentSource?.dispose();
  iceSource = windSource = currentSource = null;
  iceLayer = windLayer = currentLayer = null;
  coastSource?.dispose();
  lakeSource?.dispose();
  contourSource?.dispose();
  map = null;
  tileSource = null;
  riverSource = null;
  coastSource = null;
  lakeSource = null;
  contourSource = null;
  riverLayer = null;
  coastLayer = null;
  lakeLayer = null;
  contourLayer = null;
  findPlaceLayer = null;
  findPlaceSource = null;
  namedWaterLayer = null;
  namedWaterSource = null;
  routeLayer = null;
  routeSource = null;
  overlayLayer = null;
  overlaySource = null;
  if (session) {
    void project.atlasStudioClose(session.sessionToken).catch(() => undefined);
  }
});
</script>

{#snippet seasonFields(sample: AtlasStudioSurfaceSample)}
  {@const season = sample.terrainClimate?.season}
  {@const marine = sample.terrainClimate?.marine}
  {#if marine}
    <div>
      <dt>{$ui("Seafloor")}</dt>
      <dd>{marine.setting}</dd>
    </div>
    <div>
      <dt>{$ui("Water depth")}</dt>
      <dd>{formatMetres(marine.depthMm)}</dd>
    </div>
    <div>
      <dt>{season ? $ui("Sea temperature (est.)") : $ui("Mean sea temperature (est.)")}</dt>
      <dd>{marine.temperatureCentiC == null ? $ui("Unresolved") : formatTemperature(marine.temperatureCentiC)}</dd>
    </div>
    <div>
      <dt>{season ? $ui("Ocean current") : $ui("Mean ocean current")}</dt>
      <dd>
        {marine.currentUmS ? flowReading(marine.currentUmS[0] / 1e6, marine.currentUmS[1] / 1e6, 3) : $ui("Unresolved")}
      </dd>
    </div>
  {/if}
  {#if season}
    <div>
      <dt>{$ui("Month {0}", season.month)}</dt>
      <dd>
        {$ui(
          season.durationMilliDays / 1000 === 1 ? "{0} day" : "{0} days",
          (season.durationMilliDays / 1000).toLocaleString($displayLanguage, { maximumFractionDigits: 3 }),
        )}
      </dd>
    </div>
    <div>
      <dt>{$ui("Monthly air")}</dt>
      <dd>{formatTemperature(season.temperatureCentiC)}</dd>
    </div>
    {#if season.landSnowPpm != null}
      <div>
        <dt>{$ui("Regional snow")}</dt>
        <dd>{formatShare(season.landSnowPpm)}</dd>
      </div>
      <div>
        <dt>{$ui("Regional precipitation")}</dt>
        <dd>{$ui("{0} mm/month", season.landPrecipitationMm?.toLocaleString($displayLanguage))}</dd>
      </div>
    {/if}
    {#if season.seaIcePpm != null && season.seaIceThicknessMm != null}
      <div>
        <dt>{$ui("Sea ice")}</dt>
        <dd>{formatShare(season.seaIcePpm)}</dd>
      </div>
      <div>
        <dt>{$ui("Mean ice thickness")}</dt>
        <dd>
          {$ui(
            "{0} m",
            (season.seaIceThicknessMm / 1000).toLocaleString($displayLanguage, { maximumFractionDigits: 3 }),
          )}
        </dd>
      </div>
    {/if}
  {/if}
  <div>
    <dt>{season ? $ui("Wind") : $ui("Mean wind")}</dt>
    <dd>{flowReading(sample.windEastMilli / 1000, sample.windNorthMilli / 1000, 1)}</dd>
  </div>
{/snippet}

{#snippet monthlyFields(local: NonNullable<AtlasStudioSurfaceSample["terrainClimate"]>)}
  <div>
    <dt>{$ui("Warmest month")}</dt>
    <dd>{formatTemperature(local.warmestMonthCentiC)}</dd>
  </div>
  <div>
    <dt>{$ui("Coldest month")}</dt>
    <dd>{formatTemperature(local.coldestMonthCentiC)}</dd>
  </div>
  <div>
    <dt>{$ui("Height correction")}</dt>
    <dd>{formatTemperature(local.elevationAdjustmentCentiC)}</dd>
  </div>
{/snippet}

{#snippet moistureFields(sample: AtlasStudioSurfaceSample)}
  {#if sample.terrainClimate}
    {@const pet = sample.terrainClimate.petMm}
    <div>
      <dt><abbr title={$ui("Potential evapotranspiration")}>{$ui("PET")}</abbr></dt>
      <dd>{$ui("{0} mm/orbit", pet.toLocaleString($displayLanguage))}</dd>
    </div>
    <div>
      <dt>{$ui("P / PET")}</dt>
      <dd>{pet > 0 ? (sample.precipitationMm / pet).toFixed(2) : $ui("Unavailable · PET below 1 mm")}</dd>
    </div>
  {/if}
{/snippet}

{#snippet geologyFields(geology: NonNullable<AtlasStudioSurfaceSample["geology"]>)}
  <div>
    <dt>{$ui("Material")}</dt>
    <dd>{geology.material}</dd>
  </div>
  <div>
    <dt>{$ui("Tectonic setting")}</dt>
    <dd>{geology.setting}</dd>
  </div>
{/snippet}

{#snippet drainageFields(drainage: NonNullable<NonNullable<AtlasStudioSurfaceSample["terrainClimate"]>["drainage"]>)}
  {#if drainage.basinSurface}
    <div>
      <dt>{$ui("Basin surface")}</dt>
      <dd>
        {drainage.basinSurface === "overflowing-lake"
          ? $ui("Overflowing lake")
          : drainage.basinSurface === "closed-lake"
            ? $ui("Closed saline lake")
            : $ui("Dry salt flat")}
      </dd>
    </div>
  {/if}
  <div>
    <dt>{$ui("Drainage")}</dt>
    <dd>{drainage.closedBasin ? $ui("Closed basin") : $ui("To ocean")}</dd>
  </div>
  {#if drainage.runoffUmDay != null}
    <div>
      <dt>{$ui("Mean runoff (est.)")}</dt>
      <dd>
        {drainage.runoffUmDay === 0
          ? $ui("Below 0.001 mm/day")
          : drainage.runoffUmDay >= 65025
            ? $ui("≥ 65 mm/day")
            : $ui("{0} mm/day", riverUnits(drainage.runoffUmDay))}
      </dd>
    </div>
  {/if}
  {#if drainage.glacierMelt}
    <div>
      <dt>{$ui("Local supply")}</dt>
      <dd>{$ui("Includes glacier melt")}</dd>
    </div>
  {/if}
{/snippet}

{#snippet riverFields(river: NonNullable<AtlasStudioSurfaceSample["river"]>)}
  {#if river.source}
    <div>
      <dt>{$ui("Reach")}</dt>
      <dd>{river.source === "lake-outlet" ? $ui("Lake outlet") : $ui("Receives glacier melt")}</dd>
    </div>
  {/if}
  <div>
    <dt>{$ui("Channel width")}</dt>
    <dd>{riverUnits(river.widthMm)} m</dd>
  </div>
  <div>
    <dt>{$ui("Mean depth")}</dt>
    <dd>{riverUnits(river.meanDepthMm)} m</dd>
  </div>
  <div>
    <dt>{$ui("Flow speed")}</dt>
    <dd>{riverUnits(river.speedMmS)} m/s</dd>
  </div>
  <div>
    <dt>{$ui("Downstream")}</dt>
    <dd>
      <span class="flow-arrow" aria-hidden="true" style:transform={`rotate(${river.bearingDeg}deg)`}>↑</span>
      {$ui("{0}° from north", river.bearingDeg)}
    </dd>
  </div>
  <div>
    <dt>{$ui("Discharge")}</dt>
    <dd>{riverUnits(river.dischargeLS)} m³/s</dd>
  </div>
{/snippet}

{#snippet themeReading(sample: LocalSample)}
  {@const reading = sample.terrainClimate?.thematic}
  {#if sample.stream && visibleRoles.has("streams") && viewZoom > 7.99}
    <div>
      <dt>{$ui("Illustrative stream")}</dt>
      <dd>
        {$ui("Order {0} · weight {1}", sample.stream.order, sample.stream.accumulation)}{sample.stream.melt
          ? $ui(" · glacier melt")
          : ""}
      </dd>
    </div>
    <div>
      <dt>{$ui("Measured discharge")}</dt>
      <dd>{$ui("Unavailable for small streams")}</dd>
    </div>
  {/if}
  {#if sample.terrainClimate?.landform}
    {@const land = sample.terrainClimate.landform}
    <div>
      <dt>{$ui("Native slope")}</dt>
      <dd>{(land.slopePpm / 10000).toFixed(2)}%</dd>
    </div>
    <div>
      <dt>{$ui("Local relief")}</dt>
      <dd>{land.reliefM.toLocaleString($displayLanguage)} m{land.localHigh ? $ui(" · local summit") : ""}</dd>
    </div>
  {/if}
  {#if reading}
    <div>
      <dt>{reading.title}</dt>
      <dd><i class="theme-chip" style:background={`rgb(${reading.color.join(",")})`}></i>{reading.value}</dd>
    </div>
  {/if}
{/snippet}

{#snippet surfaceFields(sample: LocalSample)}
  <dl class="place-hero">
    {@render themeReading(sample)}
    <div>
      <dt>{sample.terrainClimate ? $ui("Mean temperature") : $ui("Temperature")}</dt>
      <dd>{formatTemperature(sample.temperatureCentiC)}</dd>
    </div>
    <div>
      <dt>{sample.terrainClimate ? $ui("Precipitation") : $ui("Rainfall")}</dt>
      <dd>{formatPrecipitation(sample, "mm")}</dd>
    </div>
  </dl>
  <div class="place-sheet">
    {#if sample.geology}
      <section aria-label={$ui("Geology")}>
        <h3>{$ui("Geology")}</h3>
        <dl>{@render geologyFields(sample.geology)}</dl>
      </section>
    {/if}
    {#if sample.terrainClimate?.drainage}
      <section aria-label={$ui("Drainage")}>
        <h3>{$ui("Drainage")}</h3>
        <dl>{@render drainageFields(sample.terrainClimate.drainage)}</dl>
      </section>
    {/if}
    {#if sample.river && visibleRoles.has("rivers")}
      <section aria-label={$ui("River")}>
        <h3>{$ui("River · orbital mean")}</h3>
        <dl>{@render riverFields(sample.river)}</dl>
      </section>
    {/if}
    {#if sample.terrainClimate}
      <section aria-label={$ui("Local conditions")}>
        <h3>{sample.terrainClimate.season ? $ui("Season") : $ui("Orbital mean")}</h3>
        <dl>{@render seasonFields(sample)}</dl>
      </section>
    {/if}
    <section aria-label={$ui("Temperature")}>
      <h3>{$ui("Temperature")}</h3>
      <dl>
        {#if sample.terrainClimate}
          {@render monthlyFields(sample.terrainClimate)}
        {:else}
          <div>
            <dt>{$ui("Northern-summer solstice")}</dt>
            <dd>{formatTemperature(sample.temperatureNhSummerCentiC)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-winter solstice")}</dt>
            <dd>{formatTemperature(sample.temperatureNhWinterCentiC)}</dd>
          </div>
        {/if}
        <div>
          <dt>{$ui("Annual range")}</dt>
          <dd>{formatTemperature(sample.seasonalRangeCentiC)}</dd>
        </div>
        <div>
          <dt>{sample.terrainClimate ? $ui("Air below 0 °C") : $ui("Freeze")}</dt>
          <dd>{formatFreeze(sample.freeze)}</dd>
        </div>
      </dl>
    </section>
    {#if !sample.terrainClimate}
      <section aria-label={$ui("Wind")}>
        <h3>{$ui("Wind")}</h3>
        <dl>
          <div>
            <dt>{$ui("Prevailing")}</dt>
            <dd>{formatWind(sample.windEastMilli, sample.windNorthMilli)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-summer")}</dt>
            <dd>{formatWind(sample.windEastNhSummerMilli, sample.windNorthNhSummerMilli)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-winter")}</dt>
            <dd>{formatWind(sample.windEastNhWinterMilli, sample.windNorthNhWinterMilli)}</dd>
          </div>
          <div>
            <dt>{$ui("Circulation")}</dt>
            <dd>{titleCase(sample.windBand)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-summer circulation")}</dt>
            <dd>{titleCase(sample.windBandNhSummer)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-winter circulation")}</dt>
            <dd>{titleCase(sample.windBandNhWinter)}</dd>
          </div>
          <div>
            <dt>{$ui("Wind flow")}</dt>
            <dd>{formatDivergence(sample.windDivergenceNanoPerS)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-summer flow")}</dt>
            <dd>{formatDivergence(sample.windDivergenceNhSummerNanoPerS)}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-winter flow")}</dt>
            <dd>{formatDivergence(sample.windDivergenceNhWinterNanoPerS)}</dd>
          </div>
        </dl>
      </section>
    {/if}
    <section aria-label={$ui("Water")}>
      <h3>{$ui("Water")}</h3>
      <dl>
        {#if sample.terrainClimate}
          {@render moistureFields(sample)}
        {:else}
          <div>
            <dt>{$ui("Northern-summer rainfall")}</dt>
            <dd>{$ui("{0} mm", sample.precipitationNhSummerMm.toLocaleString($displayLanguage))}</dd>
          </div>
          <div>
            <dt>{$ui("Northern-winter rainfall")}</dt>
            <dd>{$ui("{0} mm", sample.precipitationNhWinterMm.toLocaleString($displayLanguage))}</dd>
          </div>
          <div>
            <dt>{$ui("Aridity")}</dt>
            <dd>{formatAridity(sample.aridityPpm)}</dd>
          </div>
        {/if}
      </dl>
    </section>
    <section aria-label={$ui("Land and climate")}>
      <h3>{$ui("Land and climate")}</h3>
      <dl>
        <div>
          <dt>{$ui("Surface")}</dt>
          <dd>{titleCase(sample.surface)}</dd>
        </div>
        <div>
          <dt>{$ui("Why this biome")}</dt>
          <dd>{sample.biomeReason}</dd>
        </div>
        {#if sample.terrainClimate?.hazardPpm}
          <div>
            <dt>{$ui("Earthquake hazard")}</dt>
            <dd>{$ui("{0} of scale", formatHazard(sample.terrainClimate.hazardPpm[0]))}</dd>
          </div>
          <div>
            <dt>{$ui("Volcanic hazard")}</dt>
            <dd>{$ui("{0} of scale", formatHazard(sample.terrainClimate.hazardPpm[1]))}</dd>
          </div>
        {/if}
        {#if !sample.terrainClimate || sample.stormReason}
          <div>
            <dt>{$ui("Storms")}</dt>
            <dd>{sample.stormReason}</dd>
          </div>
          <div>
            <dt>{sample.terrainClimate ? $ui("Storm genesis") : $ui("Storm suitability")}</dt>
            <dd>{formatHazard(sample.stormSuitabilityPpm)}</dd>
          </div>
          <div>
            <dt>{$ui("Storm tracks")}</dt>
            <dd>{formatHazard(sample.stormTrackPpm)}</dd>
          </div>
          <div>
            <dt>{sample.terrainClimate ? $ui("Potential intensity") : $ui("Storm intensity")}</dt>
            <dd>{formatHazard(sample.stormIntensityPpm)}</dd>
          </div>
        {/if}
      </dl>
    </section>
  </div>
{/snippet}

<section class="studio" aria-label={$ui("Atlas Studio")} bind:this={studioRoot} bind:clientWidth={paneWidth}>
  {#if overlayAuthoring}
    {@const edits = overlayAuthoring}
    <div class="edit-bar" role="group" aria-label={$ui("Map edits")}>
      <div class="edit-title">
        <strong title={mapName}>{mapName || $ui("Physical world")}</strong>
        <span role="status" class:unsaved={edits.dirty}>
          {edits.busy ? $ui("Saving…") : edits.dirty ? $ui("Unsaved changes") : $ui("Saved")}
        </span>
      </div>
      <button
        type="button"
        title={$ui("Undo")}
        aria-label={$ui("Undo")}
        disabled={!edits.canUndo || edits.busy || !!pending}
        onclick={() => edits.undo()}><Undo2 size={15} /><span>{$ui("Undo")}</span></button>
      <button
        type="button"
        title={$ui("Redo")}
        aria-label={$ui("Redo")}
        disabled={!edits.canRedo || edits.busy || !!pending}
        onclick={() => edits.redo()}><Redo2 size={15} /><span>{$ui("Redo")}</span></button>
      <button
        type="button"
        class="save-map"
        disabled={!edits.dirty || edits.busy || !!pending}
        title={pending ? $ui("Finish or cancel the {0} first", $ui(pending)) : $ui("Save all completed edits")}
        onclick={() => void edits.save()}><Save size={15} /> {$ui("Save map")}</button>
    </div>
  {/if}
  <div class="tool-strip" inert={overlayAuthoring?.busy}>
    <button
      type="button"
      class="toggle-controls"
      aria-expanded={!collapsed}
      aria-controls={studioId + "-controls"}
      title={collapsed ? $ui("Show Atlas controls") : $ui("Hide Atlas controls")}
      aria-label={collapsed ? $ui("Show Atlas controls") : $ui("Hide Atlas controls")}
      onclick={() => (collapsed = !collapsed)}>
      {#if collapsed}<PanelLeftOpen size={16} />{:else}<PanelLeftClose size={16} />{/if}
    </button>
    <div class="sidebar-tabs" role="tablist" aria-label={$ui("Atlas tools")}>
      {#each sidebarPanes as pane (pane.id)}
        {@const badge = sidebarPaneBadge(pane.id)}
        <button
          type="button"
          role="tab"
          tabindex={sidebarPane === pane.id ? 0 : -1}
          onkeydown={(event) => navigateTabs(event, pane.id)}
          id={`${studioId}-atlas-tab-${pane.id}`}
          aria-selected={sidebarPane === pane.id}
          aria-controls={`${studioId}-atlas-pane-${pane.id}`}
          class:active={sidebarPane === pane.id}
          class:dirty={pane.id === "draw" && Boolean(overlayAuthoring?.dirty)}
          onclick={() => void selectPane(pane.id)}>
          {#if pane.id === "layers"}<Layers size={14} strokeWidth={1.8} />
          {:else if pane.id === "places"}<MapPin size={14} strokeWidth={1.8} />
          {:else if pane.id === "routes"}<Route size={14} strokeWidth={1.8} />
          {:else if pane.id === "draw"}<Pencil size={14} strokeWidth={1.8} />
          {:else}<Info size={14} strokeWidth={1.8} />{/if}
          <span>{pane.label}</span>
          {#if badge > 0}<em>{badge}</em>{/if}
        </button>
      {/each}
    </div>

    <button type="button" class="view-summary" title={viewSummary} onclick={() => void selectPane("layers")}
      >{viewSummary}</button>
  </div>
  <div
    class="body"
    class:collapsed
    inert={overlayAuthoring?.busy}
    style={`--atlas-sidebar-width: ${shownSidebarWidth}px`}>
    <aside id={studioId + "-controls"} class="atlas-sidebar" aria-label={$ui("Atlas Studio controls")}>
      {#if confirmCache}
        <div class="confirm" role="alertdialog" aria-labelledby="atlas-cache-title" aria-describedby="atlas-cache-copy">
          <strong id="atlas-cache-title">{$ui("Regenerate disposable Atlas cache?")}</strong>
          <p id="atlas-cache-copy">
            {$ui("This removes derived Atlas cache files only. It does not change canonical project files.")}
          </p>
          <div class="actions">
            <button type="button" onclick={() => void regenerate()}>{$ui("Regenerate now")}</button>
            <button type="button" onclick={() => (confirmCache = false)}>{$ui("Cancel")}</button>
          </div>
        </div>
      {/if}
      <div class="sidebar-body" bind:this={sidebarBody} inert={linking || linkArming}>
        <header class="sidebar-head" hidden={sidebarPane !== "layers"} inert={!!pending}>
          <label class="style-field">
            {$ui("Style")}
            <select
              value={styleId}
              onchange={(event) => {
                selectStyle(event.currentTarget.value);
                scheduleSession();
              }}>
              {#each styleGroups as group}
                <optgroup label={$ui(group.question)}>
                  {#each group.styles as style}
                    <option value={style.styleId}
                      >{$ui("{0} · zoom {1}", styleLabel(style.styleId), style.maxZoom)}</option>
                  {/each}
                </optgroup>
              {/each}
            </select>
          </label>
          {#if (capabilities?.presets.length ?? 0) > 0}
            <label class="style-field">
              {$ui("Preset")}
              <select
                onchange={(event) => {
                  void applyPreset(event.currentTarget.value);
                  event.currentTarget.value = "";
                }}>
                <option value="">{$ui("Saved presets")}</option>
                {#each capabilities?.presets ?? [] as preset}
                  <option value={preset.id}>{preset.name}</option>
                {/each}
              </select>
            </label>
          {/if}
          {#if terrainStyle}
            <label
              class="style-field"
              title={$ui(
                "Orbital months follow solar longitude. Seasons reverse across the equator. River sizes are orbital means.",
              )}>
              {$ui("Season")}
              <select
                aria-label={$ui("Season")}
                disabled={Boolean(terrainStyle.fixedMonth)}
                value={String(selectedMonth)}
                onchange={(event) => {
                  seasonMonth = Number(event.currentTarget.value);
                  void openSession();
                }}>
                <option value="0">{$ui("Annual overview")}</option>
                {#each ORBITAL_MONTHS as label, i}
                  <option value={String(i + 1)}>{$ui(label)}</option>
                {/each}
              </select>
            </label>
          {/if}
          {#if timeKind === "physical-offset-year"}
            <EpochControl value={offsetYears} oncommit={setOffsetYears} />
          {/if}
          {#if capabilities?.timeModes.includes("calendar-year")}
            <div class="time-row">
              <label>
                {$ui("Time")}
                <select
                  aria-label={$ui("Time mode")}
                  value={timeKind}
                  onchange={(event) => {
                    timeKind = event.currentTarget.value === "calendar-year" ? "calendar-year" : "physical-offset-year";
                    changeTime();
                  }}>
                  <option value="physical-offset-year">{$ui("Physical offset")}</option>
                  <option value="calendar-year">{$ui("Authored year")}</option>
                </select>
              </label>
              {#if timeKind === "calendar-year"}
                <label>
                  {$ui("Year")}
                  <input
                    aria-label={$ui("Authored year")}
                    type="number"
                    bind:value={authoredYear}
                    oninput={changeTime} />
                </label>
              {/if}
            </div>
          {/if}
        </header>

        <div
          hidden={sidebarPane !== "places"}
          id={`${studioId}-atlas-pane-places`}
          role="tabpanel"
          aria-labelledby={`${studioId}-atlas-tab-places`}>
          <FindPlacePanel
            variant="studio"
            disabled={loading || !epochReady()}
            searching={findPlaceSearching}
            error={findPlaceError}
            result={findPlaceResult}
            selectedId={findPlaceSelectedId}
            onsearch={(query) => void runFindPlace(query)}
            onselect={selectFindPlace}
            onpin={pinFindPlace}
            onclear={clearFindPlace} />
        </div>
        <div
          hidden={sidebarPane !== "routes"}
          id={`${studioId}-atlas-pane-routes`}
          role="tabpanel"
          aria-labelledby={`${studioId}-atlas-tab-routes`}>
          <RouteSuggestPanel
            variant="studio"
            disabled={loading || !epochReady()}
            searching={routeSearching}
            error={routeError}
            arming={routingArming}
            startPicked={Boolean(routingStart)}
            start={routingStart}
            end={routingEnd}
            result={routeResult}
            selectedId={routeSelectedId}
            onarm={armRouting}
            onselect={selectRoute}
            onaccept={acceptRoute}
            oncancel={() => (routingArming ? void finishTool() : clearRouting())} />
        </div>
        {#if sidebarPane === "layers"}
          <div
            class="sidebar-pane"
            id={`${studioId}-atlas-pane-layers`}
            role="tabpanel"
            aria-labelledby={`${studioId}-atlas-tab-layers`}>
            {#if legend}
              {@const reading = surface?.terrainClimate?.thematic}
              <section class="theme-key" aria-label={$ui("Map legend")}>
                <strong>{legend.title}{legend.unit ? " · " + legend.unit : ""}</strong>
                <span class="key-reading">
                  {#if reading}
                    <i style:background={`rgb(${reading.color.join(",")})`}></i>
                    {picked ? $ui("Selected") : $ui("Sample")} · {reading.value}
                  {:else if sampledPoint}{$ui("No reading here")}
                  {:else}{$ui("Select a spot to see its value")}{/if}
                </span>
                {#if legend.stops.length}
                  <div class="key-stops">
                    {#each legend.stops as [label, color]}
                      <span><i style:background={`rgb(${color.join(",")})`}></i>{label}</span>
                    {/each}
                  </div>
                {/if}
                {#if legend.classes.length}
                  <div class="key-classes">
                    {#each legend.classes as [label, color]}
                      <span><i style:background={`rgb(${color.join(",")})`}></i>{titleCase(label)}</span>
                    {/each}
                  </div>
                {/if}
              </section>
            {/if}
            {#if displayedStyle && visibleRoles.has("sea-temperature") && session?.activeLayerIds.includes("sea-temperature")}
              {@const sea = surface?.terrainClimate?.marine?.temperatureCentiC}
              <strong
                >{$ui("Sea temperature")} · {sea != null
                  ? formatTemperature(sea)
                  : session?.emptyTerrainLayers?.includes("sea-temperature")
                    ? $ui("No ocean at this epoch")
                    : sampledPoint
                      ? $ui("No reading here")
                      : $ui("Select a spot")}</strong>
              <div
                class="sea-scale"
                role="img"
                aria-label={$ui(
                  "Estimated sea temperature in degrees Celsius, from −3 or colder through 12 and 27 to 45 or warmer",
                )}>
                <span>≤ −3°</span><span>12°</span><span>27°</span><span>≥ 45 °C</span>
              </div>
            {/if}
            {#if styleChoice && styleId !== TERRAIN_IMAGERY_STYLE_ID && styleId !== TERRAIN_RELIEF_STYLE_ID && !styleChoice.terrainOnly}
              <button
                type="button"
                onclick={() => {
                  selectStyle(styleId, undefined, !legacyTheme);
                  scheduleSession();
                }}>
                {legacyTheme ? $ui("Use terrain layers · zoom 12") : $ui("Use legacy layers · zoom 8")}
              </button>
            {/if}
            {#if session?.kind === "terrain" && session.hasLegacyConstraints}
              <p>
                {$ui(
                  "Stored constraints only apply to legacy layers. Choose a legacy style to include them in a print.",
                )}
              </p>
            {/if}
            <p class="visibility-note">
              {$ui("Visibility applies to this view and its export. Set overlay defaults in Physical map.")}
            </p>
            <MapLayerVisibilityList
              variant="studio"
              groups={studioLayerBook}
              activeId={overlayAuthoring?.activeLayerId ?? null}
              onSelect={async (id) => {
                if (await selectPane("draw")) overlayAuthoring?.setActiveLayer(id);
              }}
              onToggle={(id) => {
                if (terrainRows.some((row) => row.id === id)) {
                  terrainRows = toggleLayer(terrainRows, id);
                  if (["sea-temperature", "no-ice", "no-hillshade", "labels"].includes(id)) {
                    void openSession();
                    return;
                  }
                  syncTerrainVisibility();
                  return;
                }
                const overlay = overlayAuthoring?.layers.find((layer) => layer.id === id);
                if (overlay && overlayAuthoring) {
                  overlayAuthoring.setVisible(id, !overlay.defaultVisible);
                  return;
                }
                layers = layers.map((layer) => (layer.id === id ? { ...layer, enabled: !layer.enabled } : layer));
                scheduleSession();
              }} />
          </div>
        {:else if sidebarPane === "draw"}
          <div
            class="sidebar-pane"
            id={`${studioId}-atlas-pane-draw`}
            role="tabpanel"
            aria-labelledby={`${studioId}-atlas-tab-draw`}>
            {#if overlayAuthoring}
              <AtlasOverlayPanel
                authoring={overlayAuthoring}
                tool={overlayTool}
                pending={!!pending}
                onToolChange={selectTool}
                bind:selectedFeatureId={overlaySelectedId}
                detectHint={overlayDetectHint}
                bind:createName={overlayCreateName}
                selection={landmassSelection}
                bind:includeOccupied
                showIncludeOccupied={activeOccupiedGeometries().length > 0}
                covered={Boolean(
                  landmassSelection &&
                  !includeOccupied &&
                  activeOccupiedGeometries().length > 0 &&
                  !displayLandmassGeometry(landmassSelection, activeOccupiedGeometries(), false),
                )}
                onCreateFromSelection={createFromLandmassSelection}
                onAddFromSelection={addFromLandmassSelection}
                onInvertSelection={() => void invertLandmassSelection()}
                onClearSelection={() => clearLandmassSelection()}
                onNamePlace={(id) => void nameOverlayFeature(id)} />
            {:else}
              <p class="pane-empty">{$ui("This map has no overlay authoring session.")}</p>
            {/if}
          </div>
        {:else if sidebarPane === "inspect"}
          <div
            class="sidebar-pane inspect-pane"
            id={`${studioId}-atlas-pane-inspect`}
            role="tabpanel"
            aria-labelledby={`${studioId}-atlas-tab-inspect`}>
            <section class="place" aria-label={$ui("Place")} aria-live="polite">
              <strong>{$ui("Place")}</strong>
              {#if surface}
                <dl class="place-summary">
                  {@render themeReading(surface)}
                  <div>
                    <dt>{$ui("Coordinates")}</dt>
                    <dd>{sampledPoint ? `${sampledPoint.lng.toFixed(4)}°, ${sampledPoint.lat.toFixed(4)}°` : "—"}</dd>
                  </div>
                  <div>
                    <dt>{surface.terrainClimate ? $ui("Native biome") : $ui("Biome")}</dt>
                    <dd>{titleCase(surface.climate)}</dd>
                  </div>
                  <div>
                    <dt>{$ui("Surface")}</dt>
                    <dd>{formatElevation(surface)}</dd>
                  </div>
                  <div>
                    <dt>{surface.terrainClimate ? $ui("Mean temperature") : $ui("Temperature")}</dt>
                    <dd>{formatTemperature(surface.temperatureCentiC)}</dd>
                  </div>
                  <div>
                    <dt>{surface.terrainClimate ? $ui("Precipitation") : $ui("Rainfall")}</dt>
                    <dd>{formatPrecipitation(surface)}</dd>
                  </div>
                </dl>
                {#if surface.terrainClimate}
                  <strong>{$ui("Local climate")}</strong>
                  <dl class="place-summary">
                    {@render seasonFields(surface)}
                    {@render monthlyFields(surface.terrainClimate)}
                    {@render moistureFields(surface)}
                  </dl>
                {/if}
                {#if surface.terrainClimate?.drainage}
                  <strong>{$ui("Drainage")}</strong>
                  <dl class="place-summary">{@render drainageFields(surface.terrainClimate.drainage)}</dl>
                {/if}
                {#if surface.geology}
                  <strong>{$ui("Geology")}</strong>
                  <dl class="place-summary">{@render geologyFields(surface.geology)}</dl>
                {/if}
                {#if surface.river && visibleRoles.has("rivers")}
                  <strong>{$ui("River · orbital mean")}</strong>
                  <dl class="place-summary">{@render riverFields(surface.river)}</dl>
                {/if}
              {:else}
                <p>{$ui("Move or click the map to sample this point.")}</p>
              {/if}
            </section>
            {#if hits.some(visibleHit)}
              <div class="inspect" role="region" aria-label={$ui("Feature inspection")}>
                <strong>{$ui("Features")}</strong>
                {#each hits.filter(visibleHit) as hit}
                  <p>
                    <span>{namedPlaceLabel(hit)}</span>
                    <small>{hit.kind}{hit.derived ? $ui(" · derived") : ""}</small>
                    <small>{derivedExplanation(hit)}</small>
                  </p>
                {/each}
              </div>
            {:else}
              <p class="pane-empty">{$ui("Click the map or press Enter to inspect the center.")}</p>
            {/if}
            {#if showHelp}
              <section class="help" aria-label={$ui("Keyboard shortcuts")}>
                <strong>{$ui("Keyboard")}</strong>
                <ul>
                  <li>{$ui("Drag or the pan pad to move the view")}</li>
                  <li>{$ui("Arrows pan (Shift for a larger step)")}</li>
                  <li>{$ui("+ / − zoom")}</li>
                  <li>{$ui("Home or 0 resets the view")}</li>
                  <li>{$ui("Enter inspects the map center or sets the next route point")}</li>
                  <li>{$ui("Escape clears inspection, drawing, or suggested routing")}</li>
                  <li>{$ui("⌘/Ctrl+Z undo overlay edits")}</li>
                  <li>{$ui("⌘/Ctrl+S save overlay edits")}</li>
                </ul>
              </section>
            {/if}
          </div>
        {/if}
      </div>
      <button
        type="button"
        class="sidebar-foot"
        onclick={() => void selectPane("inspect")}
        aria-label={$ui("Open place inspection")}>
        <span>{cursor}</span>
        {#if surface}
          <span>{titleCase(surface.climate)} · {formatTemperature(surface.temperatureCentiC)}</span>
        {:else}
          <span>{$ui("Sample a point")}</span>
        {/if}
      </button>
    </aside>
    <button
      type="button"
      class="sidebar-resizer"
      role="slider"
      aria-orientation="vertical"
      aria-label={$ui("Resize Atlas sidebar")}
      aria-valuemin={SIDEBAR_MIN}
      aria-valuemax={maxSidebarWidth}
      aria-valuenow={shownSidebarWidth}
      title={$ui("Drag to resize · Double-click to reset")}
      onpointerdown={startSidebarResize}
      ondblclick={() => setSidebarWidth(SIDEBAR_DEFAULT)}
      onkeydown={onSidebarResizeKey}></button>
    <div class="frame">
      <div class="map-space">
        {#if error}
          {@const diagnostic = explainStudioError(error)}
          <p class="error" role="alert">
            <strong>{diagnostic.title}</strong>
            <span>{diagnostic.action}</span>
            {#if diagnostic.code}<code>{diagnostic.code}</code>{/if}
            <button
              type="button"
              onclick={async () => {
                if (await finishTool()) void openSession();
              }}>{$ui("Retry")}</button>
          </p>
        {:else if stale}
          {@const diagnostic = explainStudioError(
            stale.includes("atlas.studio.stale") ? stale : `atlas.studio.stale: ${stale}`,
          )}
          <p class="stale" role="status">
            <strong>{diagnostic.title}</strong>
            <span>{diagnostic.action}</span>
            {#if diagnostic.code}<code>{diagnostic.code}</code>{/if}
            <button
              type="button"
              onclick={async () => {
                if (await finishTool()) void openSession();
              }}>{$ui("Refresh Atlas")}</button>
          </p>
        {:else if loading}
          <div class="map-busy" role="status">
            <strong>{stage}</strong>
          </div>
        {/if}
        <!-- OpenLayers owns pointer events and Studio provides keyboard navigation on this surface. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="viewport"
          role="application"
          id={studioId + "-atlas-studio-map"}
          bind:this={host}
          tabindex="0"
          aria-label={$ui("Atlas Studio map")}
          aria-keyshortcuts="ArrowLeft ArrowRight ArrowUp ArrowDown + - Home Enter Escape">
        </div>
        <MapViewControls
          zoom={viewZoom}
          min={worldMinZoom}
          max={session?.maxZoom ?? 8}
          onzoom={setViewZoom}
          onfit={resetView}
          onpan={shiftMap} />
        {#if linking && linkAnchor}
          <MapLocationLinkPanel
            {mapId}
            bind:anchor={linkAnchor}
            bind:draftChanged={linkDraftChanged}
            arming={linkArming}
            onclose={() => closeLinkPanel(true)}
            seedName={overlayLinkSeedName}
            seedRole={overlayLinkSeedRole}
            {linkEdits}
            {changeLocation}
            onlinked={() => void onPlaceLinked()}
            onresnap={() => {
              linkArming = true;
              host?.focus();
            }} />
        {/if}
        {#if routingArming}
          <span class="route-centre" aria-hidden="true"></span>
        {/if}
        {#if routingArming || linkArming || overlayTool !== "select"}
          <div class="pick-arming" role="status">
            <span>
              {#if routingArming}
                <strong>{$ui("Land route")}</strong> · {routingStart
                  ? $ui("Click the end on land or press Enter at the centre")
                  : $ui("Click the start on land or press Enter at the centre")}
              {:else if linkArming}
                <strong>{$ui("Location link")}</strong> · {$ui("Click the target point")}
              {:else}
                <strong>{activeOverlay?.name}</strong> ·
                {#if overlayTool === "polygon"}
                  {$ui("Click to add vertices. Double-click to finish")}
                {:else if overlayTool === "freehand"}
                  {$ui("Drag to draw. Release to finish")}
                {:else if landmassSelection}
                  {$ui("Choose Add to overlay or New overlay in Draw")}
                {:else}
                  {$ui("Click land to select a landmass")}
                {/if}
              {/if}
            </span>
            <button type="button" onclick={() => void finishTool()}>{$ui("Cancel · Esc")}</button>
          </div>
        {:else if routeSearching}
          <p class="pick-arming" role="status">{$ui("Finding land routes…")}</p>
        {/if}
        {#if picked && !error && !stale}
          <span class="spot-marker" style:left={picked.pixelX + "px"} style:top={picked.pixelY + "px"}></span>
        {/if}
      </div>
      {#if picked && !error && !stale}
        <div
          class="pick-overlay"
          class:flip={picked.flip}
          style={`left: ${picked.x}px; top: ${picked.y}px;`}
          role="dialog"
          aria-label={$ui("Map spot actions")}
          tabindex="-1"
          bind:this={pickPanel}>
          <button
            type="button"
            class="pick-close"
            aria-label={$ui("Close spot actions")}
            onclick={() => clearPicked(true)}>
            <X size={13} strokeWidth={2} aria-hidden="true" />
          </button>
          <strong>{picked.lng.toFixed(4)}°, {picked.lat.toFixed(4)}°</strong>
          {#if Math.abs(picked.lat) > 85}
            <span>{$ui("Beyond the Web Mercator view. Readings use the original latitude.")}</span>
          {/if}
          {#if pickedSample}
            <span
              >{titleCase(pickedSample.surface.climate)} · {formatTemperature(pickedSample.surface.temperatureCentiC)} · {formatPrecipitation(
                pickedSample.surface,
              )}</span>
            {#if pickedSample.surface.river && visibleRoles.has("rivers")}
              {@const river = pickedSample.surface.river}
              <span>{$ui("River · {0} m wide · {1} m/s", riverUnits(river.widthMm), riverUnits(river.speedMmS))}</span>
            {/if}
          {:else if sampleFailed}
            <span>{$ui("Readings unavailable at this point.")}</span>
            <button type="button" onclick={() => picked && inspectAt(picked.lng, picked.lat, true)}
              >{$ui("Retry readings")}</button>
          {:else}
            <span>{$ui("Sampling this point…")}</span>
          {/if}
          <div class="actions">
            {#each pickNameActions() as action (action.label)}
              <button type="button" onclick={action.run}>{action.label}</button>
            {/each}
            <button type="button" onclick={() => picked && openLinkPanel(picked.lng, picked.lat)}>
              {$ui("Link to entity")}
            </button>
            <button type="button" disabled={!pickedSample} onclick={() => openPlaceDetails(true)}
              >{$ui("Place details")}</button>
          </div>
        </div>
      {/if}
    </div>
  </div>
  {#if placeModal}
    <div
      class="place-backdrop"
      role="presentation"
      onclick={(event) => {
        if (event.target === event.currentTarget) closePlaceDetails();
      }}>
      <div
        bind:this={placeDialog}
        class="place-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="place-modal-title"
        tabindex="-1"
        onkeydown={trapPlaceFocus}>
        <div class="place-modal-head">
          <button type="button" class="place-close" aria-label={$ui("Close place details")} onclick={closePlaceDetails}>
            <X size={15} strokeWidth={2} aria-hidden="true" />
          </button>
          {#if modalSurface}
            <span class="place-kicker">{$ui("Place details")}</span>
            <strong id="place-modal-title">{titleCase(modalSurface.climate)}</strong>
            <span class="place-sub">{modalCoords} · {formatElevation(modalSurface)}</span>
          {:else}
            <span class="place-kicker">{$ui("Place details")}</span>
            <strong id="place-modal-title">{$ui("No sample yet")}</strong>
          {/if}
        </div>
        {#if modalSurface}
          {@render surfaceFields(modalSurface)}
        {:else}
          <p>{$ui("Move or click the map to sample this point.")}</p>
        {/if}
        <div class="place-guide">
          <button
            type="button"
            onclick={() => (guideOpen = !guideOpen)}
            aria-expanded={guideOpen}
            aria-controls="place-guide-list">
            {guideOpen ? $ui("Hide field guide") : $ui("What do these terms mean?")}
          </button>
          {#if guideOpen}
            <dl id="place-guide-list">
              {#each modalSurface?.terrainClimate ? TERRAIN_GUIDE : FIELD_GUIDE as entry}
                <div>
                  <dt>{entry.term}</dt>
                  <dd>{entry.help}</dd>
                </div>
              {/each}
            </dl>
          {/if}
        </div>
        <div class="place-modal-foot">
          {#if modalSample}
            <button
              type="button"
              onclick={() => {
                const spot = modalSample;
                closePlaceDetails();
                if (spot) openLinkPanel(spot.lng, spot.lat);
              }}>
              {$ui("Link to entity")}
            </button>
          {/if}
          <button type="button" onclick={closePlaceDetails}>{$ui("Close")}</button>
        </div>
      </div>
    </div>
  {/if}
</section>

<style>
.studio {
  position: relative;
  display: flex;
  flex-direction: column;
  container-type: inline-size;
  min-height: 0;
  width: 100%;
  height: 100%;
  flex: 1;
  background: #0d1b2a;
  color: #edf2ec;
}
.edit-bar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 8px 12px;
  border-bottom: 1px solid #405047;
  background: #1b2b24;
  font: 12px/1.4 system-ui;
}
.edit-title {
  flex: 1;
  min-width: 90px;
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 2px 12px;
}
.edit-title strong {
  min-width: 0;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 14px;
}
.edit-title span,
.visibility-note {
  color: #bfcec6;
}
.visibility-note {
  margin: 0;
}
.edit-title .unsaved {
  color: #efc688;
}
.edit-bar button {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-height: 32px;
}
.edit-bar button:disabled {
  opacity: 0.5;
  cursor: default;
}
.edit-bar .save-map:enabled {
  background: #e2bc84;
  color: #17281e;
}
.edit-bar button:enabled:hover {
  filter: brightness(1.12);
}
@container (max-width: 530px) {
  .edit-bar button span {
    display: none;
  }
}
.body {
  flex: 1;
  display: grid;
  grid-template-columns: var(--atlas-sidebar-width) 6px minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  min-height: 0;
  height: 100%;
  width: 100%;
}
.sidebar-head[hidden],
.body.collapsed .atlas-sidebar,
.body.collapsed .sidebar-resizer {
  display: none;
}
.body.collapsed {
  grid-template-columns: minmax(0, 1fr);
}
@container (max-width:690px) {
  .body:not(.collapsed) {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 56fr) minmax(0, 44fr);
  }
  .body .frame {
    grid-row: 1;
  }
  .body .atlas-sidebar {
    border-top: 1px solid #405047;
  }
  .body .sidebar-resizer,
  .body .sidebar-foot {
    display: none;
  }
}
.key-reading {
  display: flex;
  align-items: center;
  gap: 6px;
  color: #f4dbb5;
  font-variant-numeric: tabular-nums;
}
.sidebar-resizer {
  width: 6px;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: #405047;
  cursor: col-resize;
  touch-action: none;
}
.sidebar-resizer:hover,
.sidebar-resizer:focus-visible {
  background: #d5ab6c;
}
.atlas-sidebar {
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
  background: #15211d;
  font: 12px/1.4 system-ui;
}
.theme-key {
  display: grid;
  gap: 9px;
  margin: 12px 0;
  font-size: 12px;
  line-height: 1.35;
}
.key-classes {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  gap: 6px;
}
.key-classes span {
  display: flex;
  align-items: center;
  gap: 6px;
}
.theme-chip,
.theme-key i {
  display: inline-block;
  width: 12px;
  height: 12px;
  flex: none;
  border-radius: 2px;
  box-shadow: inset 0 0 0 1px #0002;
}
.theme-chip {
  margin-right: 6px;
  vertical-align: middle;
}
.key-stops {
  display: flex;
  text-align: center;
  font-variant-numeric: tabular-nums;
}
.key-stops span {
  flex: 1;
  min-width: 0;
  font-size: 11px;
}
.key-stops i {
  display: block;
  width: 100%;
  border-radius: 0;
  margin-bottom: 4px;
}
.sea-scale {
  display: grid;
  grid-template-columns: 31.25% 31.25% 1fr auto;
  margin: 8px 12px;
  font-size: 11px;
  padding-top: 12px;
  background: linear-gradient(to right in srgb-linear, #2f4197, #2aa7a6 31.25%, #e6cd70 62.5%, #bc392d) top / 100% 8px
    no-repeat;
}
.sea-scale span:nth-child(2),
.sea-scale span:nth-child(3) {
  justify-self: start;
  transform: translateX(-50%);
}
.sidebar-head {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  margin: -10px -12px 10px;
  gap: 10px;
  padding: 12px 12px 10px;
  border-bottom: 1px solid rgb(255 255 255 / 8%);
  background: #1b2822;
}
.atlas-sidebar label,
.time-row label {
  display: grid;
  gap: 4px;
  color: #b8c8bc;
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.06em;
  text-transform: uppercase;
}
.time-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 8px;
}
.atlas-sidebar :global(.find-place .find-check),
.atlas-sidebar :global(.find-place .find-prefer label) {
  display: flex;
  align-items: center;
  gap: 6px;
  text-transform: none;
  letter-spacing: 0;
  font-weight: 500;
  font-size: 11px;
  color: #edf2ec;
}
.atlas-sidebar :global(.find-place .detail-grid label) {
  display: grid;
}
.atlas-sidebar select,
.atlas-sidebar input[type="number"] {
  --control-min-height: 32px;
  min-width: 0;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 7px;
  padding: 7px 8px;
  background: #0f1a16;
  color: #edf2ec;
  font: 12px/1.3 system-ui;
  text-transform: none;
  letter-spacing: 0;
  font-weight: 500;
}
.tool-strip {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  background: #1b2822;
  padding: 5px 8px;
  border-bottom: 1px solid #36483f;
}
.sidebar-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 2px;
}
.tool-strip button {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 32px;
  padding: 4px 9px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: #c1cfc5;
  font: 600 12px/1.3 system-ui;
}
.tool-strip .toggle-controls {
  background: #304139;
  color: #edf2ec;
}
.tool-strip .view-summary {
  margin-left: auto;
  font-weight: 500;
  min-height: 24px;
  overflow-wrap: anywhere;
}
@container (max-width: 810px) {
  .tool-strip {
    gap: 2px;
  }
  .tool-strip .view-summary {
    font-size: 11px;
    min-height: 20px;
    padding: 2px 6px;
  }
  .sidebar-tabs button {
    padding: 4px 6px;
  }
}
@container (max-width: 490px) {
  .tool-strip .view-summary {
    flex-basis: 100%;
    justify-content: flex-start;
  }
  .sidebar-tabs {
    flex: 1;
    justify-content: space-evenly;
  }
  .sidebar-tabs button {
    font-size: 11px;
    padding: 4px 3px;
  }
  .sidebar-tabs button :global(svg),
  .sidebar-tabs button em {
    display: none;
  }
}
.tool-strip button:hover {
  color: #edf2ec;
  background: rgb(255 255 255 / 5%);
}
.sidebar-tabs button.active {
  background: #15211d;
  color: #edf2ec;
  box-shadow: inset 0 -2px 0 #d5ab6c;
}
.sidebar-tabs button.dirty::after {
  content: "";
  position: absolute;
  top: 1px;
  right: 1px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #d5ab6c;
}
.sidebar-tabs em {
  min-width: 14px;
  height: 14px;
  padding: 0 4px;
  border-radius: 999px;
  background: #d5ab6c;
  color: #1b2822;
  font: 700 9px/14px system-ui;
  font-style: normal;
  font-variant-numeric: tabular-nums;
}
.sidebar-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 12px 12px;
  background: #15211d;
}
.sidebar-pane,
.inspect-pane {
  display: grid;
  gap: 12px;
  align-content: start;
}
.pane-empty {
  margin: 0;
  padding: 12px;
  border: 1px dashed rgb(255 255 255 / 14%);
  border-radius: 8px;
  color: #aebdb1;
}
.sidebar-foot {
  display: grid;
  gap: 2px;
  width: 100%;
  padding: 9px 12px;
  border: 0;
  border-top: 1px solid rgb(255 255 255 / 8%);
  border-radius: 0;
  background: #1b2822;
  color: #edf2ec;
  text-align: left;
  font: 11px/1.35 system-ui;
  cursor: pointer;
}
.sidebar-foot span:first-child {
  font-variant-numeric: tabular-nums;
}
.sidebar-foot span:last-child {
  color: #aebdb1;
}
.place,
.inspect {
  display: grid;
  gap: 6px;
  padding: 10px;
  border: 1px solid rgb(255 255 255 / 8%);
  border-radius: 10px;
  background: rgb(255 255 255 / 3%);
}
.place dl,
.place p {
  margin: 0;
}
.flow-arrow {
  display: inline-block;
  font-weight: 700;
}
.place-summary > div {
  display: grid;
  grid-template-columns: 7.2em minmax(0, 1fr);
  gap: 6px 10px;
  align-items: baseline;
}
.place dt {
  overflow-wrap: anywhere;
  color: var(--theme-neutral-text-muted, #aebdb1);
  font-weight: 500;
}
.place dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
}
.place p {
  color: var(--theme-neutral-text-muted, #aebdb1);
}
.inspect p {
  margin: 0;
  display: grid;
}
.inspect small {
  color: #b8c8bc;
}
.frame {
  position: relative;
  display: flex;
  min-width: 0;
  min-height: 0;
  container-type: inline-size;
  flex-direction: column;
  background: #0d1b2a;
}
.map-space {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
}
.route-centre {
  left: 50%;
  top: 50%;
  background: radial-gradient(circle, #fff 1px, #172920 2px, transparent 3px);
}
.route-centre,
.spot-marker {
  position: absolute;
  pointer-events: none;
  transform: translate(-50%, -50%);
  width: 12px;
  height: 12px;
  border: 2px solid white;
  border-radius: 50%;
  box-shadow:
    0 0 0 2px #172920,
    inset 0 0 0 1px #172920;
}
.pick-overlay {
  position: absolute;
  z-index: 2;
  display: grid;
  gap: 4px;
  box-sizing: border-box;
  max-width: min(280px, calc(100% - 24px));
  padding: 8px 30px 8px 10px;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 8px;
  background: #1b2822f2;
  color: #edf2ec;
  font: 12px/1.4 system-ui;
  box-shadow: 0 8px 24px rgb(0 0 0 / 45%);
  max-height: calc(100% - 24px);
  overflow: auto;
  transform: translate(12px, -50%);
}
.pick-close {
  position: absolute;
  top: 5px;
  right: 5px;
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  padding: 0;
  line-height: 1;
}
.pick-overlay.flip {
  transform: translate(calc(-100% - 12px), -50%);
}
@container (max-width:610px) {
  .map-space :global(.map-link-panel) {
    top: 8px;
    max-height: calc(100% - 16px);
  }
  .map-space :global(.pan-pad) {
    display: none;
  }
  .frame .pick-overlay {
    position: relative;
    left: auto !important;
    top: auto !important;
    transform: none;
    max-width: 100%;
    max-height: 40%;
    overflow: auto;
    border-radius: 0;
    box-shadow: none;
  }
}
.pick-overlay span {
  color: #b8c8bc;
}
.pick-overlay:focus {
  outline: none;
}
.pick-overlay:focus-visible {
  outline: 2px solid var(--theme-success-border, #edf2ec);
  outline-offset: 2px;
}
.pick-arming {
  position: absolute;
  z-index: 2;
  top: 12px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  width: max-content;
  max-width: calc(100% - 24px);
  box-sizing: border-box;
  margin: 0;
  padding: 6px 10px;
  border: 1px solid #738478;
  border-radius: 10px;
  background: #1b2822f2;
  color: #edf2ec;
  font: 12px/1.4 system-ui;
}
.pick-arming span {
  flex: 1 1 auto;
  overflow-wrap: anywhere;
}
.pick-arming strong {
  color: #efc688;
}
.place-backdrop {
  position: fixed;
  inset: 0;
  z-index: 300;
  display: grid;
  place-items: center;
  padding: 20px;
  background: rgb(13 27 42 / 55%);
}
.place-modal {
  position: relative;
  display: grid;
  gap: 0;
  width: min(620px, 100%);
  max-height: min(84vh, 700px);
  overflow: auto;
  padding: 0;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 14px;
  background: #1b2822;
  color: #edf2ec;
  box-shadow: 0 22px 70px rgb(0 0 0 / 50%);
  font: 13px/1.6 system-ui;
  outline: none;
}
.place-modal-head {
  position: relative;
  display: grid;
  gap: 4px;
  padding: 22px 24px 18px;
  border-bottom: 1px solid rgb(255 255 255 / 10%);
}
.place-modal-head strong {
  font-size: 22px;
  font-weight: 700;
  letter-spacing: -0.01em;
}
.place-kicker {
  display: block;
  font-size: 11px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  opacity: 0.7;
}
.place-sub {
  color: #b8c8bc;
  font-variant-numeric: tabular-nums;
}
.place-close {
  position: absolute;
  top: 14px;
  right: 14px;
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  line-height: 1;
}
.place-hero {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
  margin: 14px 0 0;
  padding: 0;
}
.place-hero div {
  padding: 10px 12px;
  border: 1px solid rgb(255 255 255 / 8%);
  border-radius: 10px;
  background: rgb(0 0 0 / 20%);
}
.place-hero dt {
  color: var(--theme-neutral-text-muted, #aebdb1);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}
.place-hero dd {
  margin: 2px 0 0;
  font-size: 17px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.place-sheet {
  display: grid;
  padding: 6px 24px;
}
.place-sheet section {
  min-width: 0;
  padding: 14px 0;
  border-bottom: 1px solid rgb(255 255 255 / 8%);
}
.place-sheet section:last-child {
  border-bottom: 0;
}
.place-sheet h3 {
  margin: 0 0 4px;
  font-size: 12px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: #d5ab6c;
}
.place-sheet dl {
  margin: 0;
  display: grid;
}
.place-sheet dl div {
  display: grid;
  grid-template-columns: 13em minmax(0, 1fr);
  gap: 12px;
  align-items: baseline;
  min-width: 0;
  padding: 7px 0;
  border-bottom: 1px dotted rgb(255 255 255 / 7%);
}
.place-sheet dl div:last-child {
  border-bottom: 0;
}
.place-sheet dt {
  color: var(--theme-neutral-text-muted, #aebdb1);
}
.place-sheet dd {
  margin: 0;
  font-variant-numeric: tabular-nums;
  overflow-wrap: break-word;
}
.place-modal-foot {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 14px 24px 18px;
  border-top: 1px solid rgb(255 255 255 / 10%);
}
.place-guide {
  display: grid;
  gap: 10px;
  padding: 14px 24px;
  border-top: 1px solid rgb(255 255 255 / 10%);
  background: rgb(0 0 0 / 15%);
}
.place-guide > button {
  justify-self: start;
}
.place-guide dl {
  margin: 0;
  display: grid;
  gap: 10px;
}
.place-guide dl div {
  display: grid;
  gap: 2px;
  min-width: 0;
}
.place-guide dt {
  color: #d5ab6c;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0.05em;
  text-transform: uppercase;
}
.place-guide dd {
  margin: 0;
  color: #d9d0c3;
  overflow-wrap: break-word;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
button {
  border: 0;
  border-radius: 7px;
  padding: 7px 10px;
  background: #31443b;
  color: #edf2ec;
  font: 700 12px system-ui;
  cursor: pointer;
}
.viewport {
  flex: 1;
  min-width: 0;
  min-height: 0;
  height: 100%;
}
.viewport :global(.ol-viewport) {
  width: 100%;
  height: 100%;
}
.error,
.stale {
  position: absolute;
  z-index: 4;
  inset: 12px auto auto 12px;
  box-sizing: border-box;
  margin: 0;
  padding: 12px 14px;
  border: 1px solid #6c7267;
  border-radius: 10px;
  background: #192722f7;
  box-shadow: 0 6px 20px rgb(0 0 0 / 30%);
  font: 12px/1.45 system-ui;
  color: #edf2ec;
  overflow-wrap: anywhere;
  display: grid;
  gap: 4px;
  max-width: min(420px, calc(100% - 24px));
  max-height: calc(100% - 24px);
  overflow: auto;
}
.error button,
.stale button {
  margin-top: 4px;
  justify-self: start;
  background: #e2bc84;
  color: #17281e;
}
.error strong {
  color: #ffb6ae;
}
.stale strong {
  color: #efd198;
}
.error code,
.stale code {
  font:
    11px/1.3 ui-monospace,
    monospace;
  color: #b8c8bc;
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
.map-busy strong {
  font: 600 1.05rem/1.3 inherit;
}
.help,
.confirm {
  display: grid;
  gap: 6px;
  margin: 0 8px 8px;
  padding: 8px 10px;
  border: 1px solid var(--theme-neutral-border-strong, #405047);
  border-radius: 8px;
}
.help {
  margin: 0;
}
.confirm {
  background: #1b2822;
}
.help li,
.confirm p {
  margin: 0;
  color: #b8c8bc;
}
.help ul {
  margin: 0;
  padding-left: 1.2em;
}
.atlas-sidebar small {
  color: var(--theme-neutral-text-muted, #aebdb1);
}
button:focus-visible,
select:focus-visible,
input:focus-visible,
.viewport:focus-visible {
  outline: 2px solid var(--theme-success-border, #edf2ec);
  outline-offset: 2px;
}
@media (prefers-reduced-motion: reduce) {
  .studio,
  .studio * {
    transition: none !important;
    animation: none !important;
  }
}
</style>
