import type { FieldValue, MapLocation, MapPin } from "../../project/types.ts";
import type { MapAnchor } from "../../../../packages/plugin-sdk/src/maps.ts";
import type { MapCommand } from "./commands.ts";

export type LocationEdit = {
  entityId: string;
  expectedLocationsRevision: string;
  locations: { schemaVersion: 1; locations: MapLocation[] };
};
export type ChangeLocation = (entityId: string, change: MapLocation | string) => Promise<void>;

export function sameAnchor(left: unknown, right: MapAnchor | null) {
  const candidate = left as MapAnchor | undefined;
  if (!candidate || !right || candidate.kind !== right.kind) return false;
  if (candidate.kind === "provider-feature" && right.kind === "provider-feature")
    return (
      candidate.provider === right.provider &&
      candidate.featureKind === right.featureKind &&
      candidate.featureId === right.featureId
    );
  if (candidate.kind === "point" && right.kind === "point")
    return candidate.point[0] === right.point[0] && candidate.point[1] === right.point[1];
  return JSON.stringify(candidate) === JSON.stringify(right);
}

// Keep the revision and all locations (including other maps) from the first edit.
export function editLocations(
  previous: LocationEdit[],
  entityId: string,
  field: FieldValue | undefined,
  change: MapLocation | string,
) {
  const pending = previous.find((e) => e.entityId === entityId);
  const value = pending?.locations ?? (field?.value as LocationEdit["locations"] | undefined);
  if (field && (!value || value.schemaVersion !== 1 || !Array.isArray(value.locations)))
    throw new Error("Cannot read the saved locations.");
  const items = value?.locations ?? [];
  if (typeof change === "string") {
    if (!items.some((item) => item.id === change)) throw new Error("This location has already been removed.");
  } else if (
    items.some(
      (item) =>
        item.mapEntityId === change.mapEntityId &&
        item.role === change.role &&
        sameAnchor(item.anchor, change.anchor as MapAnchor),
    )
  ) {
    throw new Error("This entry is already linked here with this role.");
  }
  const locations = typeof change === "string" ? items.filter((item) => item.id !== change) : [...items, change];
  const edit: LocationEdit = {
    entityId,
    expectedLocationsRevision: pending?.expectedLocationsRevision ?? field?.revision ?? "",
    locations: { schemaVersion: 1, locations },
  };
  return [...previous.filter((e) => e.entityId !== entityId), edit];
}

export function locationCommand(edits: LocationEdit[]): MapCommand {
  return {
    kind: "EditLocations",
    label: "Change map links",
    apply: (document) => ({ ...document, linkMutations: edits }),
    invert: (before) => locationCommand(before.linkMutations ?? []),
  };
}

export function previewPins(mapId: string, pins: MapPin[], edits: LocationEdit[]): MapPin[] {
  if (!edits.length) return pins;
  const byId = new Map(pins.map((pin) => [pin.id, pin]));
  const result = pins.filter((pin) => !edits.some((edit) => edit.entityId === pin.entityId));
  for (const edit of edits)
    for (const location of edit.locations.locations) {
      if (location.mapEntityId !== mapId) continue;
      const anchor = location.anchor as MapAnchor;
      result.push(
        byId.get(location.id) ?? {
          ...location,
          entityId: edit.entityId,
          anchorKind: anchor.kind,
          resolution: "resolved",
          bounds: [null, null, null, null],
          ...(anchor.kind === "provider-feature"
            ? { provider: anchor.provider, featureId: anchor.featureId, featureKind: anchor.featureKind }
            : {}),
        },
      );
    }
  return result;
}
