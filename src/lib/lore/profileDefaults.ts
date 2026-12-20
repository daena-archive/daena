import type { ModuleContext, UUID } from "../../../packages/module-api/src/index";
import { PRESET_ID_RE } from "./profilePresetSeed.ts";
import { groupProfilePresets, qualifiedProfileEntityType, type LoadedProfilePreset } from "./profilePresets.ts";

export const PROFILE_DEFAULTS_COLLECTION = "profile-defaults";
export const PROFILE_DEFAULTS_ID = "1124a20b-ef17-4c2d-b862-d899d4e6c94b";
type DefaultsDocument = { schemaVersion: 1; defaults: Record<string, string> };
export type ProfileDefaults = {
  defaults: Record<string, string>;
  revision?: string;
  error?: string;
};
export type DefaultControls = {
  preferences: ProfileDefaults;
  ondefault: (type: string, id: string, library: LoadedProfilePreset[]) => Promise<void>;
};

function validate(document: DefaultsDocument) {
  if (
    document?.schemaVersion !== 1 ||
    !document.defaults ||
    typeof document.defaults !== "object" ||
    Array.isArray(document.defaults) ||
    Object.keys(document).length !== 2 ||
    Object.entries(document.defaults).some(
      ([type, id]) => !/^[^:\s]+:[^:\s]+$/.test(type) || typeof id !== "string" || !PRESET_ID_RE.test(id),
    )
  ) {
    throw new Error("Invalid or unsupported Profile defaults.");
  }
  if (new TextEncoder().encode(JSON.stringify(document)).length > 65536)
    throw new Error("Profile defaults exceed the 64 KiB record limit.");
}

export async function loadProfileDefaults(context: ModuleContext): Promise<ProfileDefaults> {
  const rows = await context.projectRecords.list<DefaultsDocument>(PROFILE_DEFAULTS_COLLECTION, { limit: 2 });
  if (!rows.length) return { defaults: {} };
  const [row] = rows;
  if (rows.length !== 1 || row.id !== PROFILE_DEFAULTS_ID || !row.revision)
    throw new Error("Unexpected Profile defaults record.");
  validate(row.value);
  return { defaults: row.value.defaults, revision: row.revision };
}

export async function saveProfileDefault(
  context: ModuleContext,
  current: ProfileDefaults,
  entityType: string,
  presetId: string,
  presets: LoadedProfilePreset[],
): Promise<ProfileDefaults> {
  if (current.error) throw new Error(current.error);
  const type = qualifiedProfileEntityType(entityType);
  if (!type || (presetId && !groupProfilePresets(presets, type).suggested.some((p) => p.id === presetId)))
    throw new Error("Choose a visible preset suggested for this type.");
  if ((current.defaults[type] ?? "") === presetId) return current;
  const defaults = { ...current.defaults };
  if (presetId) defaults[type] = presetId;
  else delete defaults[type];
  const document: DefaultsDocument = { schemaVersion: 1, defaults };
  validate(document);
  const saved = current.revision
    ? await context.projectRecords.update(PROFILE_DEFAULTS_COLLECTION, PROFILE_DEFAULTS_ID as UUID, document, {
        expectedRevision: current.revision,
      })
    : await context.projectRecords.create(PROFILE_DEFAULTS_COLLECTION, document, { id: PROFILE_DEFAULTS_ID });
  return { defaults, revision: saved.revision };
}

export function enabledProfileType(entityType: string | null, options: { id: string }[]) {
  const id = qualifiedProfileEntityType(entityType);
  return !options.length || options.some((option) => option.id === id) ? id : "";
}
