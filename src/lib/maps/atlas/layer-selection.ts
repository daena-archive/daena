import type { AtlasRenderRequest, AtlasTerrainStyle } from "../../project/types.ts";

export type LayerRow = { id: string; name: string; enabled: boolean };
type Selection = Pick<AtlasRenderRequest, "schemaVersion" | "activeLayerIds">;
export type ExportSelection = Selection & Pick<AtlasRenderRequest, "styleId">;
export const TERRAIN_SELECTION_VERSION = 2;

// Schema 2 originally baked light and ice into the base. Store opt-outs
// so opening an existing explicit selection preserves its appearance.
function inverted(id: string) {
  return id === "no-hillshade" || id === "no-ice";
}

// Undefined means style defaults. An empty list deliberately hides every optional layer.
export function terrainLayers(style: AtlasTerrainStyle, ids?: readonly string[]): LayerRow[] {
  return style.layers.map(({ id, name, defaultVisible }) => ({
    id,
    name,
    enabled: inverted(id) !== (ids === undefined ? defaultVisible : ids.includes(id)),
  }));
}

export function toggleLayer(rows: LayerRow[], id: string): LayerRow[] {
  return rows.map((row) => (row.id === id ? { ...row, enabled: !row.enabled } : row));
}

export function layerSelection(rows: LayerRow[], overlays: string[], terrain: boolean): Selection {
  const enabled = rows.filter((row) => row.enabled !== (terrain && inverted(row.id))).map((row) => row.id);
  return {
    schemaVersion: terrain ? TERRAIN_SELECTION_VERSION : 1,
    activeLayerIds: [...new Set([...enabled, ...overlays])].sort(),
  };
}

export function presetSelection({ schemaVersion, activeLayerIds }: Selection) {
  return schemaVersion === TERRAIN_SELECTION_VERSION
    ? { layerSelectionVersion: schemaVersion, activeLayerIds }
    : { activeLayerIds };
}
