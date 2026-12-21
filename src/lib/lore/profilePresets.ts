import { presetCopy } from "../i18n/profile-copy.ts";
import { localizeUi } from "../i18n/ui.ts";
import type { ModuleContext, ProjectModuleRecord, UUID } from "../../../packages/module-api/src/index";
import {
  cloneProfileData,
  defaultValueForKind,
  emptyProfile,
  emptyValue,
  profileValidationErrors,
  PROFILE_COLLECTION,
  PROFILE_COMPONENT_KINDS,
  PROFILE_SCHEMA_VERSION,
  withDerivedDependencies,
  type AncestrySnapshot,
  type ProfileComponent,
  type ProfileComponentKind,
  type ProfileDocument,
} from "./profile.ts";
import {
  BUNDLED_PROFILE_PRESET_SEEDS,
  CUSTOM_PRESET_ID,
  earlierBundledSeeds,
  canonicalPresetOrigin,
  isCustomPresetOrigin,
  isDndPresetOrigin,
  type BundledProfilePresetSeed,
  type LegacyPresetOrigin,
} from "./profilePresetSeed.ts";

export const PROFILE_PRESET_COLLECTION = "profile-preset";
export const PROFILE_PRESET_SCHEMA_VERSION = 1;

export type ProfilePresetDocument = {
  schemaVersion: number;
  name: string;
  description?: string;
  icon?: string;
  entityTypes?: string[];
  genre?: string;
  builtin?: boolean;
  hidden?: boolean;
  customized?: boolean;
  allocation?: ProfileDocument["allocation"];
  components: ProfileDocument["components"];
};

export const PROFILE_PRESET_ICON_KEYS = ["custom", "dnd", "fantasy", "scifi"] as const;

export type ProfilePresetIconKey = (typeof PROFILE_PRESET_ICON_KEYS)[number];

export type ProfilePresetComponentDraft = {
  id?: string;
  kind: ProfileComponentKind;
  name: string;
  scale?: string[];
  min?: number;
  max?: number;
  unit?: string;
  formula?: string;
};

export type ProfilePresetFields = {
  name: string;
  description?: string;
  entityTypes?: string[];
  genre?: string;
  icon?: string;
  components?: readonly ProfilePresetComponentDraft[];
};

export function profilePresetIconKey(icon: string | null | undefined): ProfilePresetIconKey {
  return PROFILE_PRESET_ICON_KEYS.includes(icon as ProfilePresetIconKey) ? (icon as ProfilePresetIconKey) : "custom";
}

export type LoadedProfilePreset = {
  id: UUID;
  revision: string;
  document: ProfilePresetDocument;
};

export function bundledPresetDocument(seed: BundledProfilePresetSeed): ProfilePresetDocument {
  return {
    schemaVersion: PROFILE_PRESET_SCHEMA_VERSION,
    name: seed.name,
    description: seed.description,
    icon: seed.icon,
    ...(seed.entityTypes?.length ? { entityTypes: [...seed.entityTypes] } : {}),
    ...(seed.genre ? { genre: seed.genre } : {}),
    builtin: true,
    ...(seed.allocation ? { allocation: { ...seed.allocation } } : {}),
    components: seed.components.map((component) => ({
      ...component,
      scale: component.scale ? [...component.scale] : undefined,
      dependencies: component.dependencies ? [...component.dependencies] : undefined,
      value: { ...component.value },
    })),
  };
}

export function profileFromSeed(seed: BundledProfilePresetSeed): ProfileDocument {
  const document = bundledPresetDocument(seed);
  return {
    schemaVersion: PROFILE_SCHEMA_VERSION,
    presetOrigin: seed.id,
    ...(document.allocation ? { allocation: { ...document.allocation } } : {}),
    components: document.components,
  };
}

export function profileFromPreset(id: string): ProfileDocument {
  const seed = BUNDLED_PROFILE_PRESET_SEEDS.find((preset) => preset.id === id || preset.legacyKey === id);
  if (!seed) throw new Error(localizeUi("Unknown Profile preset"));
  return profileFromSeed(seed);
}

export function profileForPresetSelection(
  presets: readonly LoadedProfilePreset[],
  selectedId: string | undefined,
): ProfileDocument {
  const selected = selectedId ? presets.find((preset) => preset.id === selectedId) : undefined;
  if (!selected) return emptyProfile();
  return {
    schemaVersion: PROFILE_SCHEMA_VERSION,
    presetOrigin: selected.id,
    ...(selected.document.allocation ? { allocation: cloneProfileData(selected.document.allocation) } : {}),
    components: cloneProfileData(selected.document.components ?? []),
  };
}

export function profilePresetLabel(id: string | undefined, presets?: readonly LoadedProfilePreset[]): string {
  const loaded = id ? presets?.find((preset) => preset.id === id) : undefined;
  if (loaded) return presetCopy(loaded.id, "name", loaded.document.name);
  if (!id || isCustomPresetOrigin(id)) return localizeUi("Custom");
  const seed = BUNDLED_PROFILE_PRESET_SEEDS.find((preset) => preset.id === id || preset.legacyKey === id);
  if (seed) return presetCopy(seed.id, "name", seed.name);
  return presets ? "" : localizeUi("Custom");
}

async function listPresetRecords(context: ModuleContext) {
  const records: ProjectModuleRecord<ProfilePresetDocument>[] = [];
  const limit = 100; // ProjectStore caps each page at 100 records.
  let offset = 0;
  while (true) {
    const page = await context.projectRecords.list<ProfilePresetDocument>(PROFILE_PRESET_COLLECTION, {
      limit,
      offset,
    });
    records.push(...page);
    if (page.length < limit) break;
    offset += page.length;
  }
  return records;
}

export async function loadAllProfilePresets(context: ModuleContext): Promise<LoadedProfilePreset[]> {
  const records = await listPresetRecords(context);
  return records
    .filter((record) => record.value)
    .map((record) => ({ id: record.id, revision: record.revision, document: record.value }));
}

export async function loadProfilePresets(context: ModuleContext): Promise<LoadedProfilePreset[]> {
  const records = await loadAllProfilePresets(context);
  return records.filter((record) => record.document.hidden !== true);
}

export async function migrateLegacyPresetOrigins(context: ModuleContext, entityIds: readonly string[]): Promise<void> {
  const failures: string[] = [];
  for (const entityId of entityIds) {
    try {
      const records = await context.records.list<ProfileDocument>(PROFILE_COLLECTION, entityId as UUID, { limit: 2 });
      const record = records[0];
      const origin = record?.value.presetOrigin;
      if (!record || typeof origin !== "string") continue;
      const canonical = canonicalPresetOrigin(origin);
      if (canonical === origin) continue;
      await context.records.update(
        PROFILE_COLLECTION,
        record.id,
        entityId as UUID,
        { ...record.value, presetOrigin: canonical },
        { expectedRevision: record.revision },
      );
    } catch (cause) {
      failures.push(cause instanceof Error ? cause.message : String(cause));
    }
  }
  if (failures.length) throw new Error(failures[0]);
}

export function stableJson(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(stableJson).join(",")}]`;
  if (value && typeof value === "object") {
    return `{${Object.entries(value as Record<string, unknown>)
      .filter(([, item]) => item !== undefined)
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([key, item]) => `${JSON.stringify(key)}:${stableJson(item)}`)
      .join(",")}}`;
  }
  return JSON.stringify(value) ?? "null";
}

export function presetDocumentMatchesSeed(stored: ProfilePresetDocument, seed: ProfilePresetDocument): boolean {
  const { hidden, customized, ...definition } = stored;
  return (
    (hidden === undefined || typeof hidden === "boolean") &&
    (customized === undefined || customized === false) &&
    stableJson(definition) === stableJson(seed)
  );
}

export async function ensureBundledProfilePresets(context: ModuleContext): Promise<void> {
  const existing = await listPresetRecords(context);
  const byId = new Map(existing.map((record) => [record.id, record]));
  const failures: string[] = [];
  for (const seed of BUNDLED_PROFILE_PRESET_SEEDS) {
    const document = bundledPresetDocument(seed);
    const stored = byId.get(seed.id as UUID);
    try {
      if (!stored) {
        await context.projectRecords.create(PROFILE_PRESET_COLLECTION, document, { id: seed.id });
        continue;
      }
      if (!stored.value || stored.value.customized) continue;
      if (!bundledPresetNeedsMigration(stored.value, seed)) continue;
      const next = stored.value.hidden ? { ...document, hidden: true } : document;
      await context.projectRecords.update(PROFILE_PRESET_COLLECTION, stored.id, next, {
        expectedRevision: stored.revision,
      });
    } catch (cause) {
      failures.push(cause instanceof Error ? cause.message : String(cause));
    }
  }
  if (failures.length) throw new Error(failures[0]);
}

export function bundledPresetNeedsMigration(stored: ProfilePresetDocument, seed: BundledProfilePresetSeed): boolean {
  if (stored.customized || presetDocumentMatchesSeed(stored, bundledPresetDocument(seed))) return false;
  return earlierBundledSeeds(seed.id).some((prior) => presetDocumentMatchesSeed(stored, bundledPresetDocument(prior)));
}

export function normalizePresetFields(fields: ProfilePresetFields): ProfilePresetFields {
  const name = fields.name.trim();
  if (!name) throw new Error(localizeUi("Preset name is required"));
  const description = fields.description?.trim() ?? "";
  const genre = fields.genre?.trim() ?? "";
  const entityTypes = [
    ...new Set(fields.entityTypes?.map((id) => qualifiedProfileEntityType(id)).filter(Boolean) ?? []),
  ];
  return {
    name,
    ...(description ? { description } : {}),
    ...(entityTypes.length ? { entityTypes } : {}),
    ...(genre ? { genre } : {}),
  };
}

function withoutPresetValueProgress(
  component: ProfileComponent,
  origin: ProfileComponent | undefined,
): ProfileComponent {
  const value = cloneProfileData(
    component.presetDefault ??
      (origin?.value.type === component.value.type ? origin.value : startingPresetValue(component)),
  );
  if (value.type === "resource" && component.value.type === "resource") {
    value.unit = component.unit ?? component.value.unit ?? value.unit;
  }
  const next: ProfileComponent = {
    id: component.id,
    kind: component.kind,
    name: component.name,
    value,
  };
  if (component.hidden) next.hidden = true;
  if (component.bands) next.bands = { ...component.bands };
  if (component.scale) next.scale = [...component.scale];
  if (component.min !== undefined) next.min = component.min;
  if (component.max !== undefined) next.max = component.max;
  if (component.unit) next.unit = component.unit;
  if (component.formula) next.formula = component.formula;
  if (component.dependencies) next.dependencies = [...component.dependencies];
  if (component.decimals !== undefined) next.decimals = component.decimals;
  return next;
}

function startingPresetValue(component: ProfileComponent): ProfileComponent["value"] {
  if (component.value.type === "resource") {
    return { type: "resource", current: null, max: null, unit: component.unit ?? component.value.unit ?? null };
  }
  if (component.value.type === "number" && component.min !== undefined) return { type: "number", value: component.min };
  return emptyValue(component.value.type);
}

function storedPresetIcon(icon: string | undefined): ProfilePresetIconKey | undefined {
  const trimmed = icon?.trim() ?? "";
  return PROFILE_PRESET_ICON_KEYS.includes(trimmed as ProfilePresetIconKey)
    ? (trimmed as ProfilePresetIconKey)
    : undefined;
}

function resolvedPresetIcon(current: string | undefined, fields: ProfilePresetFields): string | undefined {
  if (fields.icon === undefined) return current || undefined;
  return storedPresetIcon(fields.icon) ?? (current || undefined);
}

export function presetComponentId(kind: string, name: string): string {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
  return `${kind}-${slug || "component"}`;
}

function templateComponentValue(
  draft: ProfilePresetComponentDraft,
  previous: ProfileComponent | undefined,
): ProfileComponent["value"] {
  if (previous && previous.kind === draft.kind) {
    const value = cloneProfileData(previous.value);
    if (value.type === "resource" && draft.unit !== undefined) value.unit = draft.unit.trim() || null;
    return value;
  }
  const scale = draft.scale?.some((item) => item.trim()) ?? false;
  if (draft.kind === "proficiency" || (scale && draft.kind === "skill")) return { type: "rank", value: null };
  const value = defaultValueForKind(draft.kind);
  if (value.type === "number" && typeof draft.min === "number") return { type: "number", value: draft.min };
  if (value.type === "resource")
    return { type: "resource", current: null, max: null, unit: draft.unit?.trim() || null };
  return value;
}

function normalizePresetComponents(
  drafts: readonly ProfilePresetComponentDraft[],
  existing: readonly ProfileComponent[],
): ProfileComponent[] {
  const byId = new Map(existing.map((component) => [component.id, component]));
  const ids = new Set<string>();
  const components = drafts.map((draft) => {
    const name = draft.name?.trim() ?? "";
    if (!name) throw new Error(localizeUi("Component name is required"));
    if (!PROFILE_COMPONENT_KINDS.includes(draft.kind)) throw new Error(localizeUi("Unknown component kind"));
    const id = draft.id?.trim() || presetComponentId(draft.kind, name);
    if (ids.has(id)) throw new Error(localizeUi("Duplicate component id: {0}", id));
    ids.add(id);
    const previous = byId.get(id);
    const scale = draft.scale?.map((item) => item.trim()).filter(Boolean);
    if (draft.min !== undefined && draft.max !== undefined && draft.min > draft.max) {
      throw new Error(localizeUi("{0} min cannot exceed max", name));
    }
    const next: ProfileComponent = { id, kind: draft.kind, name, value: templateComponentValue(draft, previous) };
    if (previous?.bands) next.bands = { ...previous.bands };
    if (previous?.hidden) next.hidden = true;
    if (scale?.length) next.scale = scale;
    if (draft.min !== undefined) next.min = draft.min;
    if (draft.max !== undefined) next.max = draft.max;
    if (draft.unit !== undefined) {
      const unit = draft.unit.trim();
      if (unit && (next.value.type !== "resource" || previous?.unit)) next.unit = unit;
    } else if (previous?.unit) next.unit = previous.unit;
    const formula = draft.formula?.trim();
    if (draft.kind === "derived" && formula) next.formula = formula;
    return withDerivedDependencies(next);
  });
  const errors = profileValidationErrors({ schemaVersion: PROFILE_SCHEMA_VERSION, components });
  if (errors.length) throw new Error(errors[0]);
  return components;
}

// The author's starting scores may already differ from preset defaults.
// Keep a copy independent of future edits or deletion of the source preset.
export function capturePresetDefaults(draft: ProfileDocument, defaults: ProfileDocument): ProfileDocument {
  if (!draft.presetOrigin) return draft;
  const byId = new Map(defaults.components.map((c) => [c.id, c.value]));
  return {
    ...draft,
    components: draft.components.map((c) => {
      const initial = byId.get(c.id);
      return initial && c.kind !== "derived" ? { ...c, presetDefault: cloneProfileData(initial) } : c;
    }),
  };
}

export function presetFromProfile(
  profile: ProfileDocument,
  fields: ProfilePresetFields,
  origin?: ProfilePresetDocument | null,
): ProfilePresetDocument {
  const meta = normalizePresetFields(fields);
  const originById = new Map((origin?.components ?? []).map((component) => [component.id, component]));
  const icon = resolvedPresetIcon(origin?.icon, fields);
  return {
    schemaVersion: PROFILE_PRESET_SCHEMA_VERSION,
    ...meta,
    ...(icon ? { icon } : {}),
    ...(profile.allocation ? { allocation: { ...profile.allocation } } : {}),
    components: profile.components.map((component) =>
      withoutPresetValueProgress(component, originById.get(component.id)),
    ),
  };
}

export function blankProfilePreset(fields: ProfilePresetFields): ProfilePresetDocument {
  const icon = resolvedPresetIcon(undefined, fields);
  return {
    schemaVersion: PROFILE_PRESET_SCHEMA_VERSION,
    ...normalizePresetFields(fields),
    ...(icon ? { icon } : {}),
    components: fields.components === undefined ? [] : normalizePresetComponents(fields.components, []),
  };
}

export function applyPresetFields(preset: ProfilePresetDocument, fields: ProfilePresetFields): ProfilePresetDocument {
  const meta = normalizePresetFields(fields);
  const icon = resolvedPresetIcon(preset.icon, fields);
  return {
    schemaVersion: preset.schemaVersion || PROFILE_PRESET_SCHEMA_VERSION,
    ...meta,
    ...(icon ? { icon } : {}),
    ...(preset.builtin ? { builtin: true, customized: true } : {}),
    ...(preset.hidden ? { hidden: true } : {}),
    ...(preset.allocation ? { allocation: cloneProfileData(preset.allocation) } : {}),
    components:
      fields.components === undefined
        ? cloneProfileData(preset.components ?? [])
        : normalizePresetComponents(fields.components, preset.components ?? []),
  };
}

export function profilePresetComponentPreview(
  document: Pick<ProfilePresetDocument, "components">,
): { id: string; name: string; kind: ProfileComponentKind }[] {
  return (document.components ?? []).map((component) => ({
    id: component.id,
    name: component.name,
    kind: component.kind,
  }));
}

export function duplicatedProfilePreset(preset: ProfilePresetDocument, name?: string): ProfilePresetDocument {
  const copy = cloneProfileData(preset);
  delete copy.builtin;
  delete copy.hidden;
  delete copy.customized;
  return {
    ...copy,
    schemaVersion: PROFILE_PRESET_SCHEMA_VERSION,
    name: name?.trim() || `${preset.name} copy`,
  };
}

function loadedPreset(record: { id: UUID; revision: string; value: ProfilePresetDocument }): LoadedProfilePreset {
  return { id: record.id, revision: record.revision, document: record.value };
}

export async function createProfilePreset(
  context: ModuleContext,
  document: ProfilePresetDocument,
): Promise<LoadedProfilePreset> {
  const record = await context.projectRecords.create(PROFILE_PRESET_COLLECTION, document);
  return loadedPreset(record);
}

export async function updateProfilePreset(
  context: ModuleContext,
  preset: LoadedProfilePreset,
  document: ProfilePresetDocument,
): Promise<LoadedProfilePreset> {
  const record = await context.projectRecords.update(PROFILE_PRESET_COLLECTION, preset.id, document, {
    expectedRevision: preset.revision,
  });
  return loadedPreset(record);
}

export async function duplicateProfilePreset(
  context: ModuleContext,
  preset: LoadedProfilePreset,
  name?: string,
): Promise<LoadedProfilePreset> {
  return createProfilePreset(context, duplicatedProfilePreset(preset.document, name));
}

export async function setProfilePresetHidden(
  context: ModuleContext,
  preset: LoadedProfilePreset,
  hidden: boolean,
): Promise<LoadedProfilePreset> {
  const document = { ...preset.document };
  if (hidden) document.hidden = true;
  else delete document.hidden;
  return updateProfilePreset(context, preset, document);
}

export async function deleteProfilePreset(context: ModuleContext, preset: LoadedProfilePreset): Promise<void> {
  if (preset.document.builtin) throw new Error(localizeUi("Bundled presets cannot be deleted"));
  await context.projectRecords.delete(PROFILE_PRESET_COLLECTION, preset.id, { expectedRevision: preset.revision });
}

export async function resetBundledProfilePreset(
  context: ModuleContext,
  preset: LoadedProfilePreset,
): Promise<LoadedProfilePreset> {
  const seed = BUNDLED_PROFILE_PRESET_SEEDS.find((candidate) => candidate.id === preset.id);
  if (!seed) throw new Error(localizeUi("Only bundled presets can be reset"));
  return updateProfilePreset(context, preset, bundledPresetDocument(seed));
}

const PRESET_GENRE_ORDER = ["D&D", "Fantasy", "Sci-Fi"];

export function qualifiedProfileEntityType(entityType: string | null | undefined): string {
  const value = entityType?.trim() ?? "";
  if (!value || value.includes(":")) return value;
  return `daena.lore:${value}`;
}

export type ProfilePresetGroup = {
  genre: string | null;
  presets: LoadedProfilePreset[];
};

export function groupProfilePresets(
  presets: readonly LoadedProfilePreset[],
  entityType: string | null | undefined,
): { suggested: LoadedProfilePreset[]; others: ProfilePresetGroup[] } {
  const qualified = qualifiedProfileEntityType(entityType);
  const suggested: LoadedProfilePreset[] = [];
  const rest: LoadedProfilePreset[] = [];
  for (const preset of presets) {
    if (preset.document.hidden) continue;
    const types = preset.document.entityTypes;
    if (!types?.length || types.includes(qualified)) suggested.push(preset);
    else rest.push(preset);
  }
  const grouped = new Map<string | null, LoadedProfilePreset[]>();
  for (const preset of rest) {
    const genre = preset.document.genre ?? null;
    const list = grouped.get(genre) ?? [];
    list.push(preset);
    grouped.set(genre, list);
  }
  const others = [...grouped.entries()]
    .sort(([left], [right]) => genreRank(left) - genreRank(right) || (left ?? "").localeCompare(right ?? ""))
    .map(([genre, items]) => ({ genre, presets: items }));
  return { suggested, others };
}

function genreRank(genre: string | null): number {
  if (!genre) return PRESET_GENRE_ORDER.length;
  const index = PRESET_GENRE_ORDER.indexOf(genre);
  return index === -1 ? PRESET_GENRE_ORDER.length + 1 : index;
}

export function groupManagerProfilePresets(presets: readonly LoadedProfilePreset[]): ProfilePresetGroup[] {
  const grouped = new Map<string | null, LoadedProfilePreset[]>();
  for (const preset of presets) {
    const genre = preset.document.genre?.trim() || null;
    const list = grouped.get(genre) ?? [];
    list.push(preset);
    grouped.set(genre, list);
  }
  for (const list of grouped.values()) {
    list.sort(
      (left, right) => left.document.name.localeCompare(right.document.name) || left.id.localeCompare(right.id),
    );
  }
  return [...grouped.entries()]
    .sort(
      ([left], [right]) => managerGenreRank(left) - managerGenreRank(right) || (left ?? "").localeCompare(right ?? ""),
    )
    .map(([genre, items]) => ({ genre, presets: items }));
}

function managerGenreRank(genre: string | null): number {
  if (!genre) return PRESET_GENRE_ORDER.length + 1;
  const index = PRESET_GENRE_ORDER.indexOf(genre);
  return index === -1 ? PRESET_GENRE_ORDER.length : index;
}

export function defaultProfilePresetId(
  presets: readonly LoadedProfilePreset[],
  entityType: string | null | undefined,
  preferredId?: string,
): string | undefined {
  const { suggested } = groupProfilePresets(presets, entityType);
  if (preferredId && suggested.some((p) => p.id === preferredId)) return preferredId;
  const exact = suggested.filter((p) => p.document.entityTypes?.length);
  if (exact.length) return exact.length === 1 ? exact[0].id : undefined;
  // Undefined waits for a choice. The empty string means Start blank.
  return suggested.find((p) => p.id === CUSTOM_PRESET_ID)?.id ?? (suggested.length ? undefined : "");
}

export function legacyPresetOrigin(value: string | undefined): LegacyPresetOrigin | undefined {
  const seed = BUNDLED_PROFILE_PRESET_SEEDS.find((preset) => preset.legacyKey === value);
  return seed?.legacyKey;
}

export { canonicalPresetOrigin };

function componentId(kind: ProfileComponentKind, name: string): string {
  return `${kind}-${name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "")}`;
}

export const DND_ABILITY_KEYS = [
  "strength",
  "dexterity",
  "constitution",
  "intelligence",
  "wisdom",
  "charisma",
] as const;

export type DndAbilityKey = (typeof DND_ABILITY_KEYS)[number];

export type DndAncestry = {
  id: string;
  name: string;
  lineage: string;
  speed: number;
  abilities: Partial<Record<DndAbilityKey, number>>;
};

const SPECIES_ID = componentId("tag", "Species");
const SPEED_ID = componentId("attribute", "Speed");

export const DND_ANCESTRIES: DndAncestry[] = [
  { id: "hill-dwarf", name: "Hill Dwarf", lineage: "Dwarf", speed: 25, abilities: { constitution: 2, wisdom: 1 } },
  {
    id: "mountain-dwarf",
    name: "Mountain Dwarf",
    lineage: "Dwarf",
    speed: 25,
    abilities: { strength: 2, constitution: 2 },
  },
  { id: "high-elf", name: "High Elf", lineage: "Elf", speed: 30, abilities: { dexterity: 2, intelligence: 1 } },
  { id: "wood-elf", name: "Wood Elf", lineage: "Elf", speed: 35, abilities: { dexterity: 2, wisdom: 1 } },
  { id: "drow", name: "Drow", lineage: "Elf", speed: 30, abilities: { dexterity: 2, charisma: 1 } },
  {
    id: "lightfoot-halfling",
    name: "Lightfoot Halfling",
    lineage: "Halfling",
    speed: 25,
    abilities: { dexterity: 2, charisma: 1 },
  },
  {
    id: "stout-halfling",
    name: "Stout Halfling",
    lineage: "Halfling",
    speed: 25,
    abilities: { dexterity: 2, constitution: 1 },
  },
  {
    id: "human",
    name: "Human",
    lineage: "Human",
    speed: 30,
    abilities: { strength: 1, dexterity: 1, constitution: 1, intelligence: 1, wisdom: 1, charisma: 1 },
  },
  { id: "dragonborn", name: "Dragonborn", lineage: "Dragonborn", speed: 30, abilities: { strength: 2, charisma: 1 } },
  {
    id: "forest-gnome",
    name: "Forest Gnome",
    lineage: "Gnome",
    speed: 25,
    abilities: { intelligence: 2, dexterity: 1 },
  },
  {
    id: "rock-gnome",
    name: "Rock Gnome",
    lineage: "Gnome",
    speed: 25,
    abilities: { intelligence: 2, constitution: 1 },
  },
  { id: "half-elf", name: "Half-Elf", lineage: "Half-Elf", speed: 30, abilities: { charisma: 2 } },
  { id: "half-orc", name: "Half-Orc", lineage: "Half-Orc", speed: 30, abilities: { strength: 2, constitution: 1 } },
  { id: "tiefling", name: "Tiefling", lineage: "Tiefling", speed: 30, abilities: { intelligence: 1, charisma: 2 } },
];

export function dndAncestriesByLineage(): { lineage: string; ancestries: DndAncestry[] }[] {
  const groups: { lineage: string; ancestries: DndAncestry[] }[] = [];
  for (const ancestry of DND_ANCESTRIES) {
    const group = groups.find((candidate) => candidate.lineage === ancestry.lineage);
    if (group) group.ancestries.push(ancestry);
    else groups.push({ lineage: ancestry.lineage, ancestries: [ancestry] });
  }
  return groups;
}

export function hasDndAncestryField(profile: ProfileDocument) {
  return (
    (isDndPresetOrigin(profile.presetOrigin) ||
      (profile.components.some((c) => c.id === SPEED_ID && c.value.type === "number") &&
        DND_ABILITY_KEYS.every((key) =>
          profile.components.some((c) => c.id === `attribute-${key}` && c.value.type === "number"),
        ))) &&
    profile.components.some((c) => c.id === SPECIES_ID && !c.hidden && c.value.type === "text")
  );
}

export function matchingDndAncestry(profile: ProfileDocument): DndAncestry | undefined {
  const species = profile.components.find((component) => component.id === SPECIES_ID);
  if (!species || species.value.type !== "text" || !species.value.value) return undefined;
  const name = species.value.value;
  return DND_ANCESTRIES.find((ancestry) => ancestry.name === name);
}

function clampAbility(component: ProfileComponent, value: number): number {
  if (component.min !== undefined) value = Math.max(component.min, value);
  if (component.max !== undefined) value = Math.min(component.max, value);
  return value;
}

export function applyDndAncestry(profile: ProfileDocument, ancestryId: string): ProfileDocument {
  const next = ancestryId ? DND_ANCESTRIES.find((ancestry) => ancestry.id === ancestryId) : undefined;
  if (ancestryId && !next) return profile;
  const species = profile.components.find((c) => c.id === SPECIES_ID)?.value;
  if (species?.type !== "text") return profile;
  const previous = matchingDndAncestry(profile);
  if (previous === next) return profile;
  const saved = previous && species.ancestry;
  // Older Profiles have no evidence of which scores were auto-filled.
  // Treat those numbers as authored rather than guessing a bonus to subtract.
  const ancestry: AncestrySnapshot = {
    species: previous ? (saved?.species ?? null) : species.value,
    fields: {},
  };
  const components = profile.components.map((component): ProfileComponent => {
    const { id, value } = component;
    if (id === SPECIES_ID)
      return {
        ...component,
        value: next ? { type: "text", value: next.name, ancestry } : { type: "text", value: ancestry.species },
      };
    if (component.kind !== "attribute" || value.type !== "number") return component;
    const key = DND_ABILITY_KEYS.find((ability) => id === `attribute-${ability}`);
    if (!key && id !== SPEED_ID) return component;
    const prior = saved?.fields[id];
    if (prior === null || (prior && prior.applied !== value.value)) {
      ancestry.fields[id] = null;
      return component;
    }
    const before = prior ? prior.before : value.value;
    const bonus = key && next?.abilities[key];
    const applied = id === SPEED_ID ? next?.speed : bonus ? clampAbility(component, (before ?? 10) + bonus) : undefined;
    if (applied !== undefined) ancestry.fields[id] = { before, applied };
    return { ...component, value: { type: "number", value: applied ?? before } };
  });
  return { ...profile, components };
}
