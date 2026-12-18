/** Provider-neutral Maps domain types. Provider-specific selectors stay opaque. */
export type NormalizedPoint = readonly [number, number];

export const MAP_ENTITY_TYPE = "daena.maps:world-map" as const;
export const MAP_NAMESPACE = "maps" as const;
export const VECTOR_PROVIDER = "daena-openlayers" as const;
export const PHYSICAL_PROVIDER = "daena-physical" as const;
export const PHYSICAL_LAKE_FEATURE_KIND = "physical-lake" as const;
export const PHYSICAL_RIVER_FEATURE_KIND = "physical-river" as const;
export const PHYSICAL_LANDMASS_FEATURE_KIND = "physical-landmass" as const;
export const ATLAS_OROMETRY_FEATURE_KIND = "atlas-orometry" as const;
export const LORE_BINDABLE_FEATURE_KINDS = [
  PHYSICAL_LAKE_FEATURE_KIND,
  PHYSICAL_RIVER_FEATURE_KIND,
  PHYSICAL_LANDMASS_FEATURE_KIND,
  ATLAS_OROMETRY_FEATURE_KIND,
] as const;

export function isLoreBindableFeatureKind(
  kind: string | null | undefined,
): kind is (typeof LORE_BINDABLE_FEATURE_KINDS)[number] {
  return !!kind && (LORE_BINDABLE_FEATURE_KINDS as readonly string[]).includes(kind);
}
export const IMAGE_SOURCE_FORMATS = ["png", "jpeg", "svg"] as const;

/** Recorded imported-image resource budgets. Mirrored from `daena-core` maps::image. */
export const IMAGE_MAX_ENCODED_BYTES = 32 * 1024 * 1024;
export const IMAGE_MAX_PIXELS = 16_777_216;
export const IMAGE_MAX_DECODED_BYTES = IMAGE_MAX_PIXELS * 4 + 1024;
export const IMAGE_MAX_RASTER_LAYERS = 16;
export const IMAGE_MAX_UNDO_BYTES = 64 * 1024 * 1024;
export const IMAGE_MAX_PATH_POINTS = 256;
export const IMAGE_MAX_AREA_RINGS = 8;
export const IMAGE_MAX_SEMANTIC_LAYERS = 32;

/** Recorded Native Vector Map resource budgets. Mirrored from `daena-core` maps::vector. */
export const VECTOR_MAX_BYTES = 16 * 1024 * 1024;
export const VECTOR_MAX_FEATURES = 20_000;
export const VECTOR_MAX_POSITIONS = 200_000;
export const VECTOR_MAX_FEATURE_POSITIONS = 20_000;
export const VECTOR_MAX_LAYERS = 64;

/** Hierarchy relationship types owned by `daena.maps`. */
export const MAP_RELATIONSHIP = {
  DETAIL_MAP: "detail-map",
  OVERVIEW_MAP: "overview-map",
  RELATED_MAP: "related-map",
} as const;

export type MapRelationshipType = (typeof MAP_RELATIONSHIP)[keyof typeof MAP_RELATIONSHIP];

export type MapAnchor =
  | { kind: "point"; point: NormalizedPoint }
  | {
      kind: "provider-feature";
      provider: string;
      featureKind: string;
      featureId: string;
      fallbackPoint: NormalizedPoint;
    }
  | { kind: "path"; points: readonly NormalizedPoint[] }
  | { kind: "area"; rings: readonly (readonly NormalizedPoint[])[] };

export type ImageSourceFormat = (typeof IMAGE_SOURCE_FORMATS)[number];

export type MapCoordinateSpace =
  | {
      kind: "image";
      extent: readonly [number, number, number, number];
      origin: "top-left";
      units: "pixels";
    }
  | {
      kind: "world";
      extent: readonly [number, number, number, number];
      origin: "bottom-left";
      units: { id: string; label: string; metresPerUnit: number | null };
      wrapX: boolean;
    }
  | {
      kind: "geographic";
      projection: "EPSG:4326";
      extent: readonly [number, number, number, number];
      wrapX: boolean;
    };

export type MapBackgroundRef = {
  id: string;
  assetId: string;
  name: string;
  visible: boolean;
  locked: boolean;
  opacity: number;
  order: number;
  extent: readonly [number, number, number, number];
};

export type MapGridSettings = {
  visible: boolean;
  snap: boolean;
  spacing: readonly [number, number];
};

export type MapLabelV2 = {
  source: "name" | "explicit";
  text: string | null;
  size: number;
  color: string;
  haloColor: string;
  haloWidth: number;
  placement: "point" | "line" | "interior";
  offset: readonly [number, number];
  rotation: number;
  minZoom: number | null;
  maxZoom: number | null;
};

export type MapStyleV2 = {
  fill: string;
  fillOpacity: number;
  stroke: string;
  strokeOpacity?: number;
  strokeWidth: number;
  strokeDash?: readonly number[];
  pointRadius: number;
  icon?: string | null;
  iconSize?: number;
  label?: MapLabelV2;
};

export type DaenaFeaturePropertiesV2 = {
  daena: {
    layerId: string;
    semanticType: string;
    name: string | null;
    style: Partial<MapStyleV2> | null;
    label: MapLabelV2 | null;
    custom: Record<string, string | number | boolean | null>;
  };
};

export type MapDescriptor =
  | {
      schemaVersion: 1;
      provider: { id: typeof VECTOR_PROVIDER; adapterVersion: 1; sourceFormat: "daena-geojson" };
      sourceAssetId: string;
      previewAssetId: string | null;
      coordinateSpace: MapCoordinateSpace;
      backgrounds: readonly MapBackgroundRef[];
      defaultView: { center: readonly [number, number]; zoom: number; rotation: number };
      settings: { snapEnabled: boolean; grid: MapGridSettings | null };
      generation?: {
        id: "daena-landmass";
        version: 1;
        seed: number;
        settings: {
          landPercent: number;
          continentCount: number;
          coastlineRoughness: "low" | "medium" | "high";
          islandFrequency: "none" | "low" | "medium" | "high";
        };
      };
    }
  | {
      schemaVersion: 1;
      provider: { id: typeof PHYSICAL_PROVIDER; adapterVersion: 1; sourceFormat: "physical-world-v1" };
      sourceAssetId: string;
      previewAssetId: null;
      defaultView: { center: NormalizedPoint; zoom: number };
      generation: {
        id: "daena-physical-world";
        version: 1;
        seed: number;
        retryIndex: number;
        settings: {
          width: number;
          height: number;
          radiusMetres: number;
          targetLandFractionPpm: number;
          referenceWaterInventoryM3: number;
          plateCount: number;
          continentalPlateCount: number;
          tectonicActivityPpm: number;
          islandActivityPpm: number;
          tectonicStyle?: "any" | "mega" | "giant-scraps" | "dual" | "scattered";
          planetary?: {
            version: 1;
            preset: "earth-like" | "low-tilt" | "high-tilt" | "slow-rotating" | "close-orbit" | "custom";
            starLuminosityPpm: number;
            starMassPpm: number;
            semiMajorAxisMilliAu: number;
            eccentricityPpm: number;
            axialTiltMilliDeg: number;
            rotationPeriodSeconds: number;
            retainedHeatCentiC: number;
            bondAlbedoPpm: number;
            meanDensityKgM3: number;
            surfacePressurePa: number;
            oceanSalinityMgKg: number;
            radiusMetres: number;
          };
        };
      };
    };

export interface MapDate {
  calendar: "gregorian";
  era: "BCE" | "CE";
  year: number;
  month?: number;
  day?: number;
  precision: "year" | "month" | "day";
}

export interface MapLocationReference {
  id: string;
  mapEntityId: string;
  role: string;
  label: string;
  anchor: MapAnchor;
  validity: { from: MapDate | null; to: MapDate | null };
}

export interface MapLocationsField {
  schemaVersion: 1;
  locations: readonly MapLocationReference[];
}

export type MapLayerDefinition =
  | {
      id: string;
      name: string;
      order: number;
      defaultVisible: boolean;
      style: Readonly<Record<string, unknown>>;
      selector: Readonly<Record<string, unknown>>;
      kind?: "semantic";
    }
  | {
      id: string;
      name: string;
      order: number;
      defaultVisible: boolean;
      style: Readonly<Record<string, unknown>>;
      selector: Readonly<Record<string, unknown>>;
      kind: "raster";
      rasterAssetId: string;
      opacity: number;
      locked: boolean;
      blendMode?: "normal" | "multiply" | "screen" | "overlay";
    }
  | {
      id: string;
      name: string;
      order: number;
      defaultVisible: boolean;
      locked: boolean;
      opacity?: number;
      blendMode?: "normal" | "multiply" | "screen" | "overlay";
      selector: Readonly<Record<string, never>>;
      style: MapStyleV2;
      kind: "vector";
      overlayFamily?: "political" | "cultural" | "religious" | "linguistic" | "economic" | "military" | "custom" | null;
    };

export interface MapLayersField {
  schemaVersion: 1;
  layers: readonly MapLayerDefinition[];
}

export type MapFocusResult =
  | { status: "focused"; mapEntityId: string; linkId: string | null }
  | { status: "multiple-links"; locations: readonly MapLocationReference[] };

export type MapOpenResult = { mapEntityId: string; linkId: string | null };

export type MapShowResultsResult = { mapEntityId: string; locations: readonly MapLocationReference[] };

export interface MapNavigationService {
  openMap(input: { mapEntityId: string; linkId?: string; mode?: "view" | "edit" }): Promise<MapOpenResult>;
  focusEntity(input: { entityId: string; mapEntityId?: string }): Promise<MapFocusResult>;
  setDate(input: { date: MapDate | null }): Promise<{ accepted: boolean; date: MapDate | null }>;
  showResults(input: { entityIds: readonly string[]; mapEntityId?: string }): Promise<MapShowResultsResult>;
  listLocations(input: { entityId: string }): Promise<readonly MapLocationReference[]>;
}

/** Browser-side bridge implemented by a plugin that declares
 * `daena.maps/editor@1`. The host invokes these methods for shell actions;
 * all project reads, writes, and event publication remain brokered through the
 * plugin SDK. Every method is optional so a surface can support only the
 * interactions it understands. */
export interface MapsHostSurfaceProvider {
  save?: () => void | Promise<void>;
  captureSelection?: () => void | Promise<void>;
  startPick?: () => void | Promise<void>;
  setSemanticOverlay?: (frame: unknown) => void | Promise<void>;
  setDate?: (date: MapDate | null) => void | Promise<void>;
  focusByLink?: (linkId: string) => void | Promise<void>;
}

declare global {
  interface Window {
    daenaMapProvider?: MapsHostSurfaceProvider;
  }
}

/** Register the browser bridge used by the Maps host surface. */
export function registerMapsHostSurfaceProvider(provider: MapsHostSurfaceProvider): () => void {
  if (typeof window === "undefined") throw new Error("Maps host surface requires a browser runtime");
  window.daenaMapProvider = provider;
  return () => {
    if (window.daenaMapProvider === provider) delete window.daenaMapProvider;
  };
}

/** Shell-side location mutations available to module contexts (not part of
 * the public navigation service contract; both are revision-aware). */
export interface MapLocationsMutations {
  upsertLocation(input: { entityId: string; location: MapLocationReference }): Promise<void>;
  unlinkLocation(input: { entityId: string; locationId: string }): Promise<void>;
}

/** Payload of `daena.maps/selection@1`, forwarded to the shell as the
 * `maps-selection` Tauri event. `anchor` is null when nothing is capturable. */
export interface MapSelectionEvent {
  mapEntityId: string;
  anchor: MapAnchor | null;
}
