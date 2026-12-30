import { localizeUi } from "../i18n/ui.ts";
import { compareCalendarDates, compareRuntimeTimestamps, parseCalendarDate, type CalendarDate } from "../date.ts";
import {
  parseProfileValue,
  evaluateProfile,
  formatProfileValue,
  profileValidationErrors,
  type ProfileDocument,
  type ProfileValue,
} from "./profile.ts";

export const PROFILE_CHANGE_COLLECTION = "profile-change";
export const PROFILE_CHANGE_SCHEMA_VERSION = 1;
export const PROFILE_CHANGE_RELATIONSHIP = "changes_profile";

export type ProfileChangeRelationshipLike = {
  type?: string;
  sourceId?: string;
  targetId?: string;
};

export function matchingProfileChangeRels<T extends ProfileChangeRelationshipLike>(
  rels: readonly T[],
  eventId: string,
  ownerEntityId: string,
): T[] {
  return rels.filter(
    (relationship) =>
      relationship.type === PROFILE_CHANGE_RELATIONSHIP &&
      relationship.sourceId === eventId &&
      relationship.targetId === ownerEntityId,
  );
}
export const PROFILE_CHANGE_MAX_BYTES = 64 * 1024;

export type ProfilePatch = {
  componentId: string;
  value: ProfileValue;
};

export type ProfileChangeDocument = {
  schemaVersion: number;
  date: CalendarDate;
  eventId?: string;
  reason?: string;
  patches: ProfilePatch[];
};

export type StoredProfileChange = {
  id: string;
  revision: string;
  createdAt: string;
  value: ProfileChangeDocument;
  invalid?: boolean;
  error?: string;
};

export function profileChangeValidationErrors(input: unknown): string[] {
  const errors: string[] = [];
  if (!input || typeof input !== "object" || Array.isArray(input))
    return [localizeUi("Profile change must be an object")];
  const document = input as Record<string, unknown>;
  if (document.schemaVersion !== PROFILE_CHANGE_SCHEMA_VERSION) errors.push("Unsupported Profile change version");
  if (!parseCalendarDate(document.date)) errors.push("Profile change needs a date");
  if (document.eventId !== undefined && (typeof document.eventId !== "string" || !document.eventId.trim())) {
    errors.push("Profile change event must be an id");
  }
  if (document.reason !== undefined && typeof document.reason !== "string") {
    errors.push("Profile change reason must be text");
  }
  if (!Array.isArray(document.patches) || document.patches.length === 0) {
    errors.push("Profile change needs at least one patch");
    return errors;
  }
  try {
    if (new TextEncoder().encode(JSON.stringify(document)).length > PROFILE_CHANGE_MAX_BYTES) {
      errors.push("Profile change exceeds 64 KiB");
    }
  } catch {
    errors.push("Profile change exceeds 64 KiB");
  }
  const ids = new Set<string>();
  document.patches.forEach((raw, index) => {
    const label = `Patch ${index + 1}`;
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
      errors.push(`${label} is invalid`);
      return;
    }
    const patch = raw as Record<string, unknown>;
    if (typeof patch.componentId !== "string" || !patch.componentId.trim()) {
      errors.push(`${label} needs a component`);
    } else if (ids.has(patch.componentId)) errors.push(`Duplicate patch for ${patch.componentId}`);
    else ids.add(patch.componentId);
    if (!parseProfileValue(patch.value, label)) errors.push(`${label} needs a value`);
  });
  return errors;
}

export function parseProfileChange(input: unknown): ProfileChangeDocument {
  const errors = profileChangeValidationErrors(input);
  if (errors.length) throw new Error(errors[0]);
  return readProfileChange(input);
}

function readProfileChange(input: unknown): ProfileChangeDocument {
  const document = input as Record<string, unknown>;
  const date = parseCalendarDate(document.date);
  if (!date) throw new Error(localizeUi("Profile change needs a date"));
  const eventId = typeof document.eventId === "string" ? document.eventId.trim() : "";
  const reason = typeof document.reason === "string" ? document.reason.trim() : "";
  return {
    schemaVersion: PROFILE_CHANGE_SCHEMA_VERSION,
    date,
    ...(eventId ? { eventId } : {}),
    ...(reason ? { reason } : {}),
    patches: (document.patches as Record<string, unknown>[]).map((patch) => {
      const value = parseProfileValue(patch.value, "Patch");
      if (!value) throw new Error(localizeUi("Profile change patch is missing a value"));
      return { componentId: String(patch.componentId).trim(), value };
    }),
  };
}

export function valuesEqual(left: ProfileValue, right: ProfileValue): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function valuePatches(from: ProfileDocument, to: ProfileDocument): ProfilePatch[] {
  const previous = new Map(from.components.map((component) => [component.id, component]));
  const patches: ProfilePatch[] = [];
  for (const component of to.components) {
    if (component.kind === "derived") continue;
    const before = previous.get(component.id);
    if (!before || before.kind === "derived") continue;
    if (!valuesEqual(before.value, component.value)) {
      patches.push({ componentId: component.id, value: component.value });
    }
  }
  return patches;
}

export function applyPatches(profile: ProfileDocument, patches: readonly ProfilePatch[]): ProfileDocument {
  if (!patches.length) return profile;
  const byId = new Map(patches.map((patch) => [patch.componentId, patch]));
  return {
    ...profile,
    components: profile.components.map((component) => {
      const patch = byId.get(component.id);
      if (!patch || component.kind === "derived") return component;
      return { ...component, value: patch.value };
    }),
  };
}

export function effectiveChangeDate(
  change: ProfileChangeDocument,
  eventDates: ReadonlyMap<string, unknown>,
): CalendarDate | null {
  if (!change.eventId) return change.date;
  if (!eventDates.has(change.eventId)) return null;
  return parseCalendarDate(eventDates.get(change.eventId));
}

function orderedChanges(
  changes: readonly StoredProfileChange[],
  eventDates: ReadonlyMap<string, unknown>,
  pending?: StoredProfileChange,
) {
  return changes
    .flatMap((change) => {
      const date = change.invalid ? null : effectiveChangeDate(change.value, eventDates);
      return date ? [{ change, date }] : [];
    })
    .sort(
      (a, b) =>
        compareCalendarDates(a.date, b.date) ||
        // A new draft has no creation timestamp yet. It follows every saved row on that date.
        Number(a.change === pending) - Number(b.change === pending) ||
        compareRuntimeTimestamps(a.change.createdAt, b.change.createdAt) ||
        a.change.id.localeCompare(b.change.id),
    );
}

// A date includes the entire day. An edit stops at the exact row, including
// when a later event on that day overwrites one of its fields.
export function profileSequence(
  baseline: ProfileDocument,
  changes: readonly StoredProfileChange[],
  dates: ReadonlyMap<string, unknown>,
  pending?: StoredProfileChange,
) {
  let current = baseline;
  return orderedChanges(changes, dates, pending).map(({ change, date }) => {
    const before = current;
    current = applyPatches(before, change.value.patches);
    return { change, date, before, after: current };
  });
}

export type ProfileSequence = ReturnType<typeof profileSequence>;

// null selects the baseline, undefined the latest point. The last entry
// at a date includes every same-day assignment in its stored order.
export function profileAt(baseline: ProfileDocument, sequence: ProfileSequence, cutoff?: CalendarDate | null) {
  if (cutoff === null) return baseline;
  if (!cutoff) return sequence.at(-1)?.after ?? baseline;
  return sequence.findLast((row) => compareCalendarDates(row.date, cutoff) <= 0)?.after ?? baseline;
}

export function foldProfile(
  baseline: ProfileDocument,
  changes: readonly StoredProfileChange[],
  asOf: unknown | undefined,
  dates: ReadonlyMap<string, unknown> = new Map(),
) {
  let current = baseline;
  for (const { change, date } of orderedChanges(changes, dates)) {
    if (asOf !== undefined && compareCalendarDates(date, asOf) > 0) break;
    current = applyPatches(current, change.value.patches);
  }
  return current;
}

export function transitions(before: ProfileDocument, after: ProfileDocument) {
  const was = evaluateProfile(before),
    now = evaluateProfile(after);
  const old = new Map(before.components.map((c) => [c.id, c]));
  return after.components.flatMap((c) => {
    const prev = old.get(c.id);
    if (!prev) return [];
    const from = formatProfileValue(prev, was.get(c.id)) || "Unset";
    const to = formatProfileValue(c, now.get(c.id)) || "Unset";
    return from === to ? [] : [{ id: c.id, name: c.name, from, to, derived: c.kind === "derived" }];
  });
}

export type ProfileEdit = ReturnType<typeof beginProfileEdit>;
export function beginProfileEdit(
  baseline: ProfileDocument,
  changes: StoredProfileChange[],
  dates: ReadonlyMap<string, unknown>,
  date: CalendarDate,
  eventId?: string,
  targetId?: string,
) {
  const target = targetId
    ? changes.find((c) => c.id === targetId)
    : eventId
      ? changesForEvent(changes, eventId)[0]
      : unlinkedChangeAt(changes, date);
  const sequence = profileSequence(baseline, changes, dates);
  const index = sequence.findIndex((row) => row.change.id === target?.id);
  if (target && index < 0) throw Error("This entry has no effective date.");
  const before = sequence[index]?.before ?? foldProfile(baseline, changes, date, dates);
  const original = sequence[index]?.after ?? before;
  return {
    baseline,
    changes,
    dates,
    date,
    eventId,
    target,
    before,
    original,
    draft: original,
    reason: target?.value.reason ?? "",
  };
}

// Keep explicit assignments which have become equal to the preceding
// value after a backdated edit. They still matter if that edit is removed.
export function editPatches(edit: ProfileEdit) {
  const patches = new Map(edit.target?.value.patches.map((p) => [p.componentId, p]));
  const before = new Map(edit.before.components.map((c) => [c.id, c.value]));
  for (const patch of valuePatches(edit.original, edit.draft)) {
    const previous = before.get(patch.componentId);
    if (previous && valuesEqual(previous, patch.value)) patches.delete(patch.componentId);
    else patches.set(patch.componentId, patch);
  }
  return [...patches.values()];
}

export function editDirty(edit: ProfileEdit) {
  return edit.reason.trim() !== (edit.target?.value.reason ?? "") || valuePatches(edit.original, edit.draft).length > 0;
}

export function previewChange(edit: ProfileEdit, remove = false) {
  const { date, target, changes, dates, baseline } = edit;
  const patches = remove ? [] : editPatches(edit);
  const replacement: StoredProfileChange = {
    id: target?.id ?? "draft",
    revision: "",
    createdAt: target?.createdAt ?? "",
    value: { date, schemaVersion: PROFILE_CHANGE_SCHEMA_VERSION, eventId: edit.eventId, patches },
  };
  const others = changes.filter((c) => c.id !== target?.id);
  const next = patches.length ? [...others, replacement] : others;
  const sequence = profileSequence(baseline, next, dates, target ? undefined : replacement);
  const sameDay = sequence.filter((row) => compareCalendarDates(row.date, date) === 0);
  const final = sameDay.at(-1)?.after ?? foldProfile(baseline, next, date, dates);
  const prior = profileSequence(baseline, changes, dates);
  const byId = new Map(prior.map((row) => [row.change.id, row]));
  const later = sequence.flatMap((row) => {
    const previous = byId.get(row.change.id);
    if (!previous || row.change.id === replacement.id || compareCalendarDates(row.date, date) < 0) return [];
    const diff = transitions(previous.before, row.before);
    return diff.length ? [{ ...row, diff }] : [];
  });
  return {
    sameDay,
    final,
    later,
    latest: transitions(prior.at(-1)?.after ?? baseline, sequence.at(-1)?.after ?? baseline),
    patches,
  };
}

export function changesForEvent(changes: readonly StoredProfileChange[], eventId: string): StoredProfileChange[] {
  return changes.filter((change) => !change.invalid && change.value.eventId === eventId);
}

export function unlinkedChangeAt(
  changes: readonly StoredProfileChange[],
  date: unknown,
): StoredProfileChange | undefined {
  return changes.find(
    (change) =>
      !change.invalid &&
      !change.value.eventId &&
      change.value.date.calendar === parseCalendarDate(date)?.calendar &&
      compareCalendarDates(change.value.date, date) === 0,
  );
}

// Validate saved assignments on their own. Evaluating derived bounds against
// the baseline here would ignore inputs set by earlier rows.
export function recordedPatchErrors(profile: ProfileDocument, patches: readonly ProfilePatch[]): string[] {
  const components = [];
  const fields = new Map(profile.components.map((field) => [field.id, field]));
  for (const patch of patches) {
    const field = fields.get(patch.componentId);
    if (!field || field.kind === "derived") return ["Unknown or calculated Profile field " + patch.componentId];
    if (field.value.type !== patch.value.type) return [field.name + " has an incompatible recorded value"];
    components.push({ ...field, value: patch.value });
  }
  return profileValidationErrors({ schemaVersion: profile.schemaVersion, components });
}

export function patchedProfileErrors(profile: ProfileDocument, patches: readonly ProfilePatch[]): string[] {
  const errors = recordedPatchErrors(profile, patches);
  return errors.length ? errors : profileValidationErrors(applyPatches(profile, patches));
}
