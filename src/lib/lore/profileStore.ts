import { parseCalendarDate } from "$lib/date";
import { buildModuleContext } from "$lib/modules/context";
import { project } from "$lib/project/client";
import type { ModuleContext, ModuleManifest, UUID } from "../../../packages/module-api/src/index";
import loreManifestJson from "../../../packages/modules/lore/manifest.json";
import {
  emptyProfile,
  parseProfile,
  PROFILE_ALREADY_EXISTS,
  PROFILE_COLLECTION,
  type ProfileDocument,
} from "./profile";
import { ensureBundledProfilePresets } from "./profilePresets";
import { LEGACY_PRESET_IDS } from "./profilePresetSeed";
import {
  editPatches,
  beginProfileEdit,
  transitions,
  type ProfileEdit,
  foldProfile,
  parseProfileChange,
  patchedProfileErrors,
  recordedPatchErrors,
  matchingProfileChangeRels,
  PROFILE_CHANGE_COLLECTION,
  PROFILE_CHANGE_RELATIONSHIP,
  PROFILE_CHANGE_SCHEMA_VERSION,
  type ProfileChangeDocument,
  type StoredProfileChange,
} from "./profileHistory";

export type StoredProfile = {
  id: UUID;
  revision: string;
  value: ProfileDocument;
  error?: string;
  invalid?: boolean;
};

export async function ensureProjectProfilePresets(projectId: string): Promise<void> {
  const context = buildModuleContext(loreManifestJson as unknown as ModuleManifest, projectId);
  await ensureBundledProfilePresets(context);
  const manifest = loreManifestJson as { id?: string };
  await project.replaceRecordStringField(
    manifest.id ?? "daena.lore",
    PROFILE_COLLECTION,
    "presetOrigin",
    Object.entries(LEGACY_PRESET_IDS),
  );
}

export const PROFILE_CHANGED_EVENT = "daena:profile-changed";
export const PROFILE_TIMELINE_EVENT = "daena:profile-timeline-changed";

export function notifyProfileChanged(entityId: string) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(PROFILE_CHANGED_EVENT, { detail: { entityId } }));
}

export function notifyProfileTimelineChanged(eventId: string) {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent(PROFILE_TIMELINE_EVENT, { detail: { eventId } }));
}

async function listOwnerProfiles(context: ModuleContext, ownerEntityId: string) {
  return context.records.list<unknown>(PROFILE_COLLECTION, ownerEntityId as UUID, {
    limit: 2,
  });
}

async function listAllRecords<T>(context: ModuleContext, collection: string, ownerEntityId: string) {
  const records: Awaited<ReturnType<ModuleContext["records"]["list"]>> = [];
  let offset = 0;
  while (true) {
    const page = await context.records.list<T>(collection, ownerEntityId as UUID, {
      limit: 100,
      offset,
      sort: "updatedAt",
    });
    records.push(...page);
    if (page.length < 100) break;
    offset += page.length;
  }
  return records;
}

export async function loadProfile(context: ModuleContext, ownerEntityId: string): Promise<StoredProfile | null> {
  const records = await listOwnerProfiles(context, ownerEntityId);
  const record = records[0];
  if (!record) return null;
  const duplicate = records.length > 1 ? PROFILE_ALREADY_EXISTS : undefined;
  try {
    return {
      id: record.id,
      revision: record.revision,
      value: parseProfile(record.value),
      error: duplicate,
    };
  } catch (cause) {
    return {
      id: record.id,
      revision: record.revision,
      value: emptyProfile(),
      error: duplicate ?? (cause instanceof Error ? cause.message : String(cause)),
      invalid: true,
    };
  }
}

export async function loadProfileChanges(
  context: ModuleContext,
  ownerEntityId: string,
  baseline?: ProfileDocument,
): Promise<StoredProfileChange[]> {
  const records = await listAllRecords<unknown>(context, PROFILE_CHANGE_COLLECTION, ownerEntityId);
  const changes: StoredProfileChange[] = [];
  for (const record of records) {
    try {
      const value = parseProfileChange(record.value);
      const error = baseline ? recordedPatchErrors(baseline, value.patches)[0] : undefined;
      changes.push({
        id: record.id,
        revision: record.revision,
        createdAt: record.createdAt,
        value,
        ...(error ? { invalid: true, error } : {}),
      });
    } catch (cause) {
      changes.push({
        id: record.id,
        revision: record.revision,
        createdAt: record.createdAt,
        value: {
          schemaVersion: PROFILE_CHANGE_SCHEMA_VERSION,
          date: { calendar: "gregorian", year: 1, era: "CE", precision: "year" },
          patches: [{ componentId: "_invalid", value: { type: "text", value: null } }],
        },
        invalid: true,
        error: cause instanceof Error ? cause.message : String(cause),
      });
    }
  }
  return changes;
}

export async function resolveEventDates(
  eventIds: readonly string[],
  names?: Map<string, string>,
): Promise<Map<string, unknown>> {
  const dates = new Map<string, unknown>();
  const unique = [...new Set(eventIds.filter(Boolean))];
  await Promise.all(
    unique.map(async (eventId) => {
      try {
        const entity = await project.getEntity(eventId);
        if (!entity || entity.deleted) return;
        names?.set(eventId, entity.name);
        const fields = await project.listFields(eventId);
        const startsAt = fields.find((field) => field.key === "startsAt")?.value;
        dates.set(eventId, startsAt);
      } catch {
        // Missing events drop out of the map so fold skips their changes.
      }
    }),
  );
  return dates;
}

export async function eventDatesForChanges(
  changes: readonly StoredProfileChange[],
  overlay?: { eventId: string; date: unknown },
): Promise<Map<string, unknown>> {
  const dates = await resolveEventDates(changes.map((change) => change.value.eventId ?? ""));
  if (overlay?.eventId) dates.set(overlay.eventId, overlay.date);
  return dates;
}

export async function loadFoldedProfile(
  context: ModuleContext,
  ownerEntityId: string,
  asOf?: unknown,
): Promise<{ profile: StoredProfile | null; changes: StoredProfileChange[]; folded: ProfileDocument | null }> {
  const profile = await loadProfile(context, ownerEntityId);
  if (!profile || profile.invalid)
    return { profile, changes: [], folded: profile?.invalid ? null : (profile?.value ?? null) };
  const changes = await loadProfileChanges(context, ownerEntityId, profile.value);
  const eventDates = await resolveEventDates(changes.map((change) => change.value.eventId ?? ""));
  return { profile, changes, folded: foldProfile(profile.value, changes, asOf, eventDates) };
}

export async function createProfile(
  context: ModuleContext,
  ownerEntityId: string,
  value: ProfileDocument = emptyProfile(),
): Promise<StoredProfile> {
  const existing = await listOwnerProfiles(context, ownerEntityId);
  if (existing.length) throw new Error(PROFILE_ALREADY_EXISTS);
  const parsed = parseProfile(value);
  const record = await context.records.create(PROFILE_COLLECTION, ownerEntityId as UUID, parsed);
  const stored = { id: record.id, revision: record.revision, value: parseProfile(record.value) };
  notifyProfileChanged(ownerEntityId);
  return stored;
}

export async function saveProfile(
  context: ModuleContext,
  ownerEntityId: string,
  stored: StoredProfile,
  value: ProfileDocument,
): Promise<StoredProfile> {
  const parsed = parseProfile(value);
  const record = await context.records.update(PROFILE_COLLECTION, stored.id, ownerEntityId as UUID, parsed, {
    expectedRevision: stored.revision,
  });
  const next = { id: record.id, revision: record.revision, value: parseProfile(record.value) };
  notifyProfileChanged(ownerEntityId);
  return next;
}

// In addition to the target record revision, check the inputs to the
// draft. A newly inserted earlier row can change its meaning.
export async function assertProfileCurrent(
  context: ModuleContext,
  owner: string,
  stored: StoredProfile,
  changes: StoredProfileChange[],
  edit?: ProfileEdit,
) {
  const [fresh, rows] = await Promise.all([
    loadProfile(context, owner),
    loadProfileChanges(context, owner, stored.value),
  ]);
  if (!fresh || fresh.invalid || stored.id !== fresh.id)
    throw Error("The Profile was replaced or removed. Your draft is still open.");
  const sameRows =
    changes.length === rows.length &&
    changes.every((c) => rows.some((row) => row.id === c.id && row.revision === c.revision));
  let conflict = stored.revision !== fresh.revision || !sameRows;
  let details = transitions(stored.value, fresh.value);
  if (edit) {
    const dates = await resolveEventDates([...rows.map((c) => c.value.eventId ?? ""), edit.eventId ?? ""]);
    const sources = new Set(changes.map((c) => c.value.eventId));
    sources.add(edit.eventId);
    for (const [id, value] of edit.dates)
      if (
        sources.has(id) &&
        JSON.stringify(parseCalendarDate(dates.get(id))) !== JSON.stringify(parseCalendarDate(value))
      )
        conflict = true;
    if (rows.some((c) => c.value.eventId && !edit.dates.has(c.value.eventId) && dates.has(c.value.eventId)))
      conflict = true;
    if (edit.eventId && !parseCalendarDate(dates.get(edit.eventId)))
      throw Error("The event is missing or no longer dated. Your draft is still open.");
    if (conflict) {
      const latest = beginProfileEdit(fresh.value, rows, dates, edit.date, edit.eventId, edit.target?.id);
      details = transitions(edit.original, latest.original);
    }
  }
  if (conflict)
    throw Error(
      "Saved Profile, date or history changed. " +
        details.map((d) => d.name + " " + d.from + " → " + d.to).join(", ") +
        " Your draft is still open. Review it before discarding and reopening.",
    );
}

export async function commitProfileEdit(
  context: ModuleContext,
  timeline: ModuleContext,
  owner: string,
  stored: StoredProfile,
  edit: ProfileEdit,
) {
  const patches = editPatches(edit);
  const { target, eventId, date } = edit;
  if (!patches.length) throw Error("Change at least one value or confirm removal.");
  await assertProfileCurrent(context, owner, stored, edit.changes, edit);
  const errors = patchedProfileErrors(edit.before, patches);
  if (errors.length) throw Error(errors[0]);
  const reason = edit.reason.trim();
  const value = parseProfileChange({
    schemaVersion: PROFILE_CHANGE_SCHEMA_VERSION,
    date,
    patches,
    ...(eventId ? { eventId } : {}),
    ...(reason ? { reason } : {}),
  });
  let createdLink = false;
  if (eventId) {
    const links = matchingProfileChangeRels(await timeline.relationships.list(eventId as UUID), eventId, owner);
    if (!links.length) {
      const source = await project.getEntity(eventId);
      if (!source?.revision) throw Error("Reload the event and try again.");
      await timeline.relationships.create(
        { sourceId: eventId as UUID, targetId: owner as UUID, type: PROFILE_CHANGE_RELATIONSHIP, metadata: {} },
        { expectedRevision: source.revision, requestId: crypto.randomUUID() },
      );
      createdLink = true;
    }
  }
  try {
    if (target) await updateProfileChange(context, owner, target, value);
    else await createProfileChange(context, owner, value);
  } catch (error) {
    if (createdLink && eventId && !(await loadProfileChanges(context, owner)).some((c) => c.value.eventId === eventId))
      await unlinkEventProfileChange(timeline, owner, eventId);
    throw error;
  }
}

export async function removeProfileEntry(
  context: ModuleContext,
  timeline: ModuleContext,
  owner: string,
  target: StoredProfileChange,
  changes: StoredProfileChange[],
) {
  await deleteProfileChange(context, owner, target);
  const eventId = target.value.eventId;
  if (eventId && !changes.some((c) => c.id !== target.id && c.value.eventId === eventId))
    await unlinkEventProfileChange(timeline, owner, eventId);
}

export async function unlinkEventProfileChange(
  timeline: ModuleContext,
  ownerEntityId: string,
  eventId: string,
): Promise<void> {
  const fromEvent = matchingProfileChangeRels(
    await timeline.relationships.list(eventId as UUID),
    eventId,
    ownerEntityId,
  );
  const rels = fromEvent.length
    ? fromEvent
    : matchingProfileChangeRels(await timeline.relationships.list(ownerEntityId as UUID), eventId, ownerEntityId);
  for (const relationship of rels) {
    await timeline.relationships.delete(relationship.id as UUID, PROFILE_CHANGE_RELATIONSHIP, {
      expectedRevision: relationship.revision,
    });
  }
}

export async function createProfileChange(
  context: ModuleContext,
  ownerEntityId: string,
  value: ProfileChangeDocument,
): Promise<StoredProfileChange> {
  const parsed = parseProfileChange(value);
  const record = await context.records.create(PROFILE_CHANGE_COLLECTION, ownerEntityId as UUID, parsed);
  const stored = {
    id: record.id,
    revision: record.revision,
    createdAt: record.createdAt,
    value: parseProfileChange(record.value),
  };
  notifyProfileChanged(ownerEntityId);
  return stored;
}

export async function updateProfileChange(
  context: ModuleContext,
  ownerEntityId: string,
  stored: StoredProfileChange,
  value: ProfileChangeDocument,
): Promise<StoredProfileChange> {
  const parsed = parseProfileChange(value);
  const record = await context.records.update(
    PROFILE_CHANGE_COLLECTION,
    stored.id as UUID,
    ownerEntityId as UUID,
    parsed,
    { expectedRevision: stored.revision },
  );
  const next = {
    id: record.id,
    revision: record.revision,
    createdAt: record.createdAt,
    value: parseProfileChange(record.value),
  };
  notifyProfileChanged(ownerEntityId);
  return next;
}

export async function deleteProfileChange(
  context: ModuleContext,
  ownerEntityId: string,
  stored: StoredProfileChange,
): Promise<void> {
  await context.records.delete(PROFILE_CHANGE_COLLECTION, stored.id as UUID, ownerEntityId as UUID, {
    expectedRevision: stored.revision,
  });
  notifyProfileChanged(ownerEntityId);
}

export async function deleteProfile(
  context: ModuleContext,
  ownerEntityId: string,
  stored: StoredProfile,
  timeline: ModuleContext,
): Promise<void> {
  const records = await listAllRecords<unknown>(context, PROFILE_CHANGE_COLLECTION, ownerEntityId);
  // Include stale links from earlier removals as well as current history.
  const links = await timeline.relationships.list(ownerEntityId as UUID);
  for (const link of links) {
    if (link.type === PROFILE_CHANGE_RELATIONSHIP && link.targetId === ownerEntityId)
      await timeline.relationships.delete(link.id, PROFILE_CHANGE_RELATIONSHIP, { expectedRevision: link.revision });
  }
  for (const record of records) {
    await context.records.delete(PROFILE_CHANGE_COLLECTION, record.id as UUID, ownerEntityId as UUID, {
      expectedRevision: record.revision,
    });
  }
  await context.records.delete(PROFILE_COLLECTION, stored.id, ownerEntityId as UUID, {
    expectedRevision: stored.revision,
  });
  notifyProfileChanged(ownerEntityId);
}
