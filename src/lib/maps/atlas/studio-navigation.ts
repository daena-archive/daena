import type { AtlasRenderCapabilities, AtlasRenderRequest } from "$lib/project/client";

export type MapPoint = [number, number];
export type MapCamera = { center: MapPoint; zoom: number };

// Only pane-local choices cross the renderer boundary. A return always opens a fresh session.
export type StudioView = {
  camera?: MapCamera;
  inspection?: MapPoint;
  settings?: StudioSettings;
};

type StudioSettings = {
  styleId: string;
  legacy: boolean;
  terrainIds: string[];
  legacyIds: string[];
  visibility: Record<string, boolean>;
  seasonMonth: number;
  offsetYears: number;
  timeKind: "physical-offset-year" | "calendar-year";
  authoredYear: number;
};

export type StudioApi = {
  updatePresets: (presets: AtlasRenderCapabilities["presets"]) => void;
  finishTool: () => Promise<boolean>;
  pendingTask: () => string | null;
  refresh: () => void;
  requestRegenerate: () => void;
  toggleHelp: () => void;
  exportView: () => AtlasRenderRequest | null;
  capture: () => StudioView | undefined;
  focus: (point: MapPoint, featureId?: string) => void;
};
