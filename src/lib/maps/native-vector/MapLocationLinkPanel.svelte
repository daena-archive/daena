<script lang="ts">
import { untrack } from "svelte";
import { schemaLabels } from "$lib/i18n/manifest-copy";
import { ui } from "$lib/i18n/ui";
import {
  ATLAS_OROMETRY_FEATURE_KIND,
  isLoreBindableFeatureKind,
  MAP_ENTITY_TYPE,
  PHYSICAL_LANDMASS_FEATURE_KIND,
  PHYSICAL_LAKE_FEATURE_KIND,
  PHYSICAL_RIVER_FEATURE_KIND,
  type MapAnchor,
} from "../../../../packages/plugin-sdk/src/maps";
import { project, type Entity, type MapLocation, type MapPin } from "$lib/project/client";

import { previewPins, sameAnchor, type LocationEdit, type ChangeLocation } from "../editor/location-commands";

type CreateTypeOption = { value: string; label: string };

let {
  mapId,
  anchor = $bindable<MapAnchor | null>(null),
  arming = false,
  docked = false,
  inert = false,
  seedName = "",
  seedRole = "",
  onclose,
  onresnap,
  linkEdits,
  changeLocation,
  onlinked,
  draftChanged = $bindable(false),
  onopen,
}: {
  mapId: string;
  anchor?: MapAnchor | null;
  arming?: boolean;
  docked?: boolean;
  inert?: boolean;
  seedName?: string;
  seedRole?: string;
  onclose: () => void;
  onresnap: () => void;
  linkEdits: LocationEdit[];
  changeLocation: ChangeLocation;
  onlinked?: (entityId: string) => void;
  draftChanged?: boolean;
  onopen?: (entityId: string) => void;
} = $props();

let mode = $state<"existing" | "create">("existing");
let role = $state("story-location");
let search = $state("");
let entities = $state<Entity[]>([]);
let selectedEntityId = $state<string | null>(null);
let createName = $state("");
let createTypes = $state<CreateTypeOption[]>([]);
let createType = $state("");

let status = $state("");
let busy = $state(false);
let existing = $state<MapPin[]>([]);
let pointX = $state<number | undefined>();
let pointY = $state<number | undefined>();
let confirmedX = $state("");
let confirmedY = $state("");

const contextualExisting = $derived(
  previewPins(mapId, existing, linkEdits).filter((pin) => sameAnchor(pin.anchor, anchor)),
);
const duplicate = $derived(
  contextualExisting.some((pin) => pin.entityId === selectedEntityId && pin.role === (role.trim() || "story-location")),
);
const pendingCoordinates = $derived(
  anchor?.kind !== "provider-feature" && (String(pointX ?? "") !== confirmedX || String(pointY ?? "") !== confirmedY),
);

// Only user changes create a draft. Loading pins and seeding the form are read-only.
let initialRole = $state<string>();
let initialName = $state<string>();
let initialType = $state<string>();
let chosenEntity = $state<string>();
let movedPoint = $state(false);

function clearLinkDraft() {
  initialRole = initialName = initialType = chosenEntity = undefined;
  movedPoint = false;
}

$effect(() => {
  draftChanged =
    pendingCoordinates ||
    movedPoint ||
    (initialRole !== undefined && role !== initialRole) ||
    (initialName !== undefined && createName !== initialName) ||
    (initialType !== undefined && createType !== initialType) ||
    (chosenEntity !== undefined && chosenEntity === selectedEntityId);
});

function entityTypeLabel(entityType: string | null | undefined): string {
  return $schemaLabels.type(entityType);
}

function preferCreateType(options: CreateTypeOption[]): string {
  return options.find((option) => option.value === "daena.lore:place")?.value ?? options[0]?.value ?? "";
}

async function refreshCreateTypes() {
  const modules = await project.listModuleManifests().catch(() => []);
  const options: CreateTypeOption[] = [];
  const seen = new Set<string>();
  for (const module of modules) {
    if (!module.enabled) continue;
    for (const schema of module.schemas ?? []) {
      for (const entityType of schema.entityTypes ?? []) {
        if (!entityType?.id || entityType.id === MAP_ENTITY_TYPE || seen.has(entityType.id)) continue;
        seen.add(entityType.id);
        const label = entityType.name?.trim() || entityType.id;
        options.push({ value: entityType.id, label });
      }
    }
  }
  options.sort((left, right) => left.label.localeCompare(right.label));
  createTypes = options;
  if (!options.some((option) => option.value === createType)) {
    createType = preferCreateType(options);
  }
}

function anchorLabel(value: MapAnchor | null): string {
  if (!value) return $ui("Nothing selected");
  if (value.kind === "provider-feature" && value.featureKind === "geojson-feature") {
    return seedName.trim() || contextualExisting[0]?.label || $ui("Map feature");
  }
  if (value.kind === "provider-feature") return `${value.featureKind} ${value.featureId}`.trim();
  if (value.kind === "point") return $ui("Point ({0}, {1})", value.point[0].toFixed(3), value.point[1].toFixed(3));
  if (value.kind === "path") return $ui("Path ({0} points)", value.points.length);
  if (value.kind === "area")
    return $ui(value.rings.length === 1 ? "Area ({0} ring)" : "Area ({0} rings)", value.rings.length);
  return $ui("Selection");
}

function anchorPoint(value: MapAnchor | null): [number, number] | null {
  if (!value) return null;
  if (value.kind === "point") return [value.point[0], value.point[1]];
  if (value.kind === "provider-feature") return [value.fallbackPoint[0], value.fallbackPoint[1]];
  if (value.kind === "path" && value.points[0]) return [value.points[0][0], value.points[0][1]];
  if (value.kind === "area" && value.rings[0]?.[0]) return [value.rings[0][0][0], value.rings[0][0][1]];
  return null;
}

function fillCoordinates(value: MapAnchor | null) {
  const [x, y] = anchorPoint(value) ?? [0.5, 0.5];
  pointX = x;
  pointY = y;
  confirmedX = String(x);
  confirmedY = String(y);
  status = "";
}

function applyCoordinates() {
  if (anchor?.kind === "provider-feature") {
    status = $ui("This location is bound to a map feature");
    return;
  }
  const x = Number(pointX);
  const y = Number(pointY);
  if (!Number.isFinite(x) || !Number.isFinite(y) || x < 0 || x > 1 || y < 0 || y > 1) {
    status = $ui("Coordinates must be between 0 and 1");
    return;
  }
  if (pendingCoordinates) movedPoint = true;
  anchor = { kind: "point", point: [x, y] };
  status = "";
}

async function refreshEntities() {
  const page = await project
    .queryEntities({
      query: search.trim() || undefined,
      excludedEntityTypes: [MAP_ENTITY_TYPE],
      sortField: "name",
      sortDirection: "asc",
      limit: 120,
    })
    .catch(() => ({ items: [] as Entity[] }));
  entities = page.items ?? [];
  if (!entities.some((entity) => entity.id === selectedEntityId)) {
    selectedEntityId = entities[0]?.id ?? null;
  }
}

let pinRequest = 0;
async function refreshExisting() {
  const request = ++pinRequest;
  const pins = await project.listMapPins(mapId).catch(() => null);
  if (request === pinRequest && pins) existing = pins;
}

function buildLocation(label: string): MapLocation {
  if (!anchor) throw new Error($ui("Choose a map location first"));
  return {
    id: crypto.randomUUID(),
    mapEntityId: mapId,
    role: role.trim() || "story-location",
    label,
    anchor,
    validity: { from: null, to: null },
  };
}

async function linkExisting() {
  if (busy || pendingCoordinates || duplicate) return;
  if (!selectedEntityId) {
    status = $ui("Choose an entity");
    return;
  }
  const entity = entities.find((item) => item.id === selectedEntityId);
  if (!entity) {
    status = $ui("Choose an entity");
    return;
  }
  busy = true;
  status = "";
  try {
    await changeLocation(entity.id, buildLocation(entity.name));
    status = $ui("Link added. Save the map to keep it.");
    clearLinkDraft();
    onlinked?.(entity.id);
  } catch (cause) {
    status = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

async function createAndLink() {
  if (busy || pendingCoordinates) return;
  const name = createName.trim();
  if (!name) {
    status = $ui("Enter a name");
    return;
  }
  if (!createType) {
    status = $ui("No creatable entity types are enabled");
    return;
  }
  busy = true;
  status = "";
  try {
    const location = buildLocation(name);
    const created = await project.createEntity(name, createType);
    try {
      await changeLocation(created.id, { ...location, label: created.name });
    } catch (cause) {
      createName = "";
      mode = "existing";
      search = created.name;
      await refreshEntities();
      selectedEntityId = created.id;
      throw new Error(
        `${created.name} was created. Retry the link from Existing. ${cause instanceof Error ? cause.message : String(cause)}`,
      );
    }
    createName = "";
    await refreshEntities();
    status = $ui("Created {0}. Save the map to keep the link.", created.name);
    clearLinkDraft();
    onlinked?.(created.id);
  } catch (cause) {
    status = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

async function unlink(pin: MapPin) {
  busy = true;
  try {
    await changeLocation(pin.entityId, pin.id);
    status = $ui("Link removed. Save the map to keep this change.");
    onlinked?.(pin.entityId);
  } catch (cause) {
    status = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}

let hydroNamed = false;
$effect(() => {
  if (hydroNamed || anchor?.kind !== "provider-feature") return;
  if (anchor.featureKind === PHYSICAL_LAKE_FEATURE_KIND) {
    role = "lake";
    mode = "create";
    hydroNamed = true;
  } else if (anchor.featureKind === PHYSICAL_RIVER_FEATURE_KIND) {
    role = "river";
    mode = "create";
    hydroNamed = true;
  } else if (anchor.featureKind === PHYSICAL_LANDMASS_FEATURE_KIND) {
    role = "landmass";
    mode = "create";
    hydroNamed = true;
  } else if (anchor.featureKind === ATLAS_OROMETRY_FEATURE_KIND) {
    role = seedRole.trim() || "orometry";
    if (seedName.trim()) createName = seedName.trim();
    mode = "create";
    hydroNamed = true;
  } else if (anchor.featureKind === "geojson-feature") {
    if (seedRole.trim()) role = seedRole.trim();
    if (seedName.trim()) createName = seedName.trim();
    if (seedRole.trim() || seedName.trim()) mode = "create";
    hydroNamed = true;
  }
});

$effect(() => {
  void refreshCreateTypes();
});

$effect(() => {
  fillCoordinates(anchor);
});

$effect(() => {
  void search;
  void refreshEntities();
});

$effect(() => {
  void mapId;
  void linkEdits;
  // The last message belongs to the previous undo/redo state.
  if (!untrack(() => busy)) status = "";
  void refreshExisting();
});

$effect(() => {
  if (!anchor) return;
  if (anchor.kind === "provider-feature") {
    if (isLoreBindableFeatureKind(anchor.featureKind) || anchor.featureKind === "geojson-feature") return;
    createName = `${anchor.featureKind} ${anchor.featureId}`.trim();
  } else if (!createName.trim()) {
    createName = "Untitled place";
  }
});
</script>

<aside class="map-link-panel" class:docked {inert} aria-label={$ui("Link location")}>
  <header>
    <strong role="status"
      >{arming || !anchor ? $ui("Choose a point or feature on the map.") : anchorLabel(anchor)}</strong>
    <button type="button" class="quiet-button" disabled={busy} onclick={onclose}>
      {arming || !anchor ? $ui("Cancel") : $ui("Close")}
    </button>
  </header>

  {#if !arming && anchor}
    <div class="target">
      <label class="stack">
        {$ui("Role")}
        <input
          type="text"
          maxlength="64"
          value={role}
          oninput={(event) => {
            initialRole ??= role;
            role = event.currentTarget.value;
          }} />
      </label>
      {#if anchor.kind !== "provider-feature"}
        <div class="coords">
          <label>{$ui("X")}<input type="number" min="0" max="1" step="any" bind:value={pointX} /></label>
          <label>{$ui("Y")}<input type="number" min="0" max="1" step="any" bind:value={pointY} /></label>
        </div>
        <div class="row">
          <button type="button" class="quiet-button" onclick={applyCoordinates}>{$ui("Apply coordinates")}</button>
          {#if pendingCoordinates}<button type="button" class="quiet-button" onclick={() => fillCoordinates(anchor)}
              >{$ui("Reset coordinates")}</button
            >{/if}
          <button type="button" class="quiet-button" onclick={onresnap}>{$ui("Use map click")}</button>
        </div>
      {/if}
    </div>
    {#if contextualExisting.length > 0}
      <div class="existing-links" aria-label={$ui("Links at this location")}>
        {#each contextualExisting as pin (pin.id)}
          <div class="existing-row">
            <div>
              <strong>{pin.label || pin.role}</strong>
              <small>{pin.resolution === "unresolved" ? $ui("Deleted or missing target") : pin.role}</small>
            </div>
            <div class="row">
              {#if onopen}<button
                  type="button"
                  class="quiet-button"
                  disabled={busy || pin.resolution === "unresolved"}
                  onclick={() => onopen?.(pin.entityId)}>{$ui("Open")}</button
                >{/if}
              <button type="button" class="quiet-button" disabled={busy} onclick={() => void unlink(pin)}
                >{$ui("Unlink")}</button>
            </div>
          </div>
        {/each}
      </div>
    {/if}

    <div class="destination">
      <div class="mode-row" role="group" aria-label={$ui("Link mode")}>
        <button
          type="button"
          class="quiet-button"
          class:active={mode === "existing"}
          onclick={() => (mode = "existing")}>{$ui("Existing")}</button>
        <button type="button" class="quiet-button" class:active={mode === "create"} onclick={() => (mode = "create")}
          >{$ui("Create")}</button>
      </div>

      {#if mode === "existing"}
        <input
          type="search"
          aria-label={$ui("Search entities…")}
          placeholder={$ui("Search entities…")}
          bind:value={search} />
        <div class="entity-list" role="listbox" aria-label={$ui("Entities")}>
          {#if entities.length === 0}
            <p>{search.trim() ? $ui("No matching entities.") : $ui("No entities to link yet.")}</p>
          {:else}
            {#each entities as entity (entity.id)}
              <button
                type="button"
                role="option"
                aria-selected={entity.id === selectedEntityId}
                class:selected={entity.id === selectedEntityId}
                onclick={() => (chosenEntity = selectedEntityId = entity.id)}>
                <strong>{entity.name}</strong>
                <small>{entityTypeLabel(entity.entity_type)}</small>
              </button>
            {/each}
          {/if}
        </div>
        <button
          type="button"
          class="primary-button"
          disabled={busy || !anchor || !selectedEntityId || pendingCoordinates || duplicate}
          onclick={() => void linkExisting()}>{$ui("Link entity")}</button>
      {:else}
        <p class="hint">{$ui("The new entry saves immediately. Undo and Discard affect its map link only.")}</p>
        <input
          type="text"
          aria-label={$ui("New entry name")}
          placeholder={role === "lake"
            ? $ui("Lake name")
            : role === "river"
              ? $ui("River name")
              : role === "landmass"
                ? $ui("Landmass name")
                : role === "city"
                  ? $ui("City name")
                  : role === "province"
                    ? $ui("Province name")
                    : $ui("New entry name")}
          maxlength="120"
          value={createName}
          oninput={(event) => {
            initialName ??= createName;
            createName = event.currentTarget.value;
          }} />
        {#if createTypes.length === 0}
          <p class="hint">{$ui("Enable a lore module with entity types to create entries from the map.")}</p>
        {:else}
          <select
            value={createType}
            aria-label={$ui("Entity type")}
            onchange={(event) => {
              initialType ??= createType;
              createType = event.currentTarget.value;
            }}>
            {#each createTypes as option (option.value)}
              <option value={option.value}>{$schemaLabels.type(option.value, option.label)}</option>
            {/each}
          </select>
        {/if}
        <button
          type="button"
          class="primary-button"
          disabled={busy || !anchor || pendingCoordinates || !createName.trim() || !createType}
          onclick={() => void createAndLink()}>{$ui("Create and link")}</button>
      {/if}
    </div>
  {/if}

  {#if pendingCoordinates && !status}<p role="status">{$ui("Apply or reset the coordinates before linking.")}</p>{/if}
  {#if duplicate && mode === "existing"}<p role="status">{$ui("Already linked here with this role.")}</p>{/if}
  {#if status}<p class="status" role="status">{status}</p>{/if}
</aside>

<style>
.map-link-panel {
  position: absolute;
  z-index: 6;
  top: 70px;
  right: 14px;
  display: grid;
  width: min(340px, calc(100% - 28px));
  max-height: calc(100% - 90px);
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  overflow: auto;
  padding: 0 14px 10px;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.map-link-panel.docked {
  position: static;
  z-index: auto;
  width: auto;
  max-height: min(38%, 320px);
  flex: 0 0 auto;
  border: 0;
  border-radius: 0;
  border-bottom: 1px solid var(--line);
  background: var(--selection-bg);
}
header {
  position: sticky;
  top: 0;
  background: inherit;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding-top: 8px;
}
header button {
  flex-shrink: 0;
}
.row,
.mode-row,
.coords,
.target,
.destination,
.existing-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}
.target {
  align-items: end;
}
label {
  display: grid;
  gap: 4px;
  flex: 1 1 96px;
  min-width: 0;
}
.stack,
.coords,
.destination input,
select {
  flex: 1 1 180px;
}
input,
select {
  width: 100%;
  min-width: 0;
  min-height: var(--control-min-height);
  box-sizing: border-box;
  padding: 6px 8px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--ink);
}
.entity-list {
  flex: 2 1 240px;
  max-height: 100px;
  overflow: auto;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
}
p {
  margin: 0;
  padding: 4px;
}
.entity-list button {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  width: 100%;
  min-height: var(--control-min-height);
  gap: 6px;
  padding: 8px;
  border: 0;
  background: transparent;
  color: var(--ink);
  text-align: left;
  overflow-wrap: anywhere;
  cursor: pointer;
}
.entity-list button:hover {
  background: var(--surface-muted);
}
.mode-row button.active,
.entity-list button.selected {
  background: var(--action-bg);
  color: var(--action-ink);
}
small {
  font-size: 12px;
}
.existing-row {
  justify-content: space-between;
}
</style>
