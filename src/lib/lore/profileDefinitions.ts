import {
  formulaDependencies,
  profileValidationErrors,
  type ProfileComponent,
  type ProfileDocument,
} from "./profile.ts";
import type { StoredProfileChange } from "./profileHistory.ts";
import { stableJson, type ProfilePresetDocument } from "./profilePresets.ts";

export function fieldReferences(
  fields: readonly ProfileComponent[],
  changes: readonly StoredProfileChange[],
  id: string,
) {
  const formulas = fields.filter((c) => formulaDependencies(c.formula)?.includes(id)).map((c) => c.name);
  const entries = changes.filter((c) => c.value.patches.some((p) => p.componentId === id));
  return { formulas, entries, protected: !!(formulas.length || entries.length || changes.some((c) => c.invalid)) };
}

export function definitionErrors(
  doc: ProfileDocument,
  original?: ProfileDocument,
  changes: StoredProfileChange[] = [],
) {
  const errors = profileValidationErrors(doc);
  if (original && !doc.components.length) errors.push("Keep at least one field.");
  const fields = new Map(doc.components.map((c) => [c.id, c]));
  for (const c of doc.components) {
    if ((c.value.type === "rank" || c.value.type === "enum") && !c.scale?.length)
      errors.push(c.name + " needs a scale.");
  }
  for (const c of original?.components ?? []) {
    const field = fields.get(c.id);
    const refs = fieldReferences(doc.components, changes, c.id);
    if (!field && refs.protected) errors.push(c.name + " is referenced. Hide it instead.");
    if (!field) continue;
    if (
      field.kind !== c.kind ||
      field.value.type !== c.value.type ||
      JSON.stringify(c.value) !== JSON.stringify(field.value)
    )
      errors.push(c.name + " must keep its starting value and kind.");
    if (refs.entries.length || changes.some((change) => change.invalid)) {
      if (
        JSON.stringify(c.scale) !== JSON.stringify(field.scale) ||
        c.min !== field.min ||
        c.max !== field.max ||
        c.unit !== field.unit
      )
        errors.push(c.name + " has recorded values. Keep its scale, units and bounds or hide it.");
    }
    if (changes.length && c.formula !== field.formula)
      errors.push(c.name + " would change historical calculations. Add a new field instead.");
  }
  if (new TextEncoder().encode(JSON.stringify(doc)).length > 65536) errors.push("This definition exceeds 64 KiB.");
  return errors;
}

export function presetDifference(current: ProfilePresetDocument, seed: ProfilePresetDocument) {
  const before = new Map(current.components.map((c) => [c.id, c]));
  const after = new Set(seed.components.map((c) => c.id));
  const changed = seed.components
    .filter((c) => before.has(c.id) && stableJson(before.get(c.id)) !== stableJson(c))
    .map((c) => c.name);
  const added = seed.components.filter((c) => !before.has(c.id)).map((c) => c.name);
  const removed = current.components.filter((c) => !after.has(c.id)).map((c) => c.name);
  const meta = (["name", "description", "genre", "icon", "entityTypes", "allocation"] as const).filter(
    (key) => JSON.stringify(current[key]) !== JSON.stringify(seed[key]),
  );
  return (
    [
      meta.length ? "Restore " + meta.join(", ") : "",
      changed.length ? "Reset " + changed.join(", ") : "",
      added.length ? "Bring back " + added.join(", ") : "",
      removed.length ? "Remove " + removed.join(", ") : "",
      current.hidden ? "Make visible" : "",
      current.components.some((c, i) => c.id !== seed.components[i]?.id) ? "Restore field order" : "",
    ]
      .filter(Boolean)
      .join(". ") || "Already matches the bundled definition."
  );
}
