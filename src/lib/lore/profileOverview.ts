import { compareCalendarDates, type CalendarDate } from "../date.ts";
import {
  evaluateProfile,
  formatProfileValue,
  profileHighlight,
  profileScale,
  profileScore,
  PROFILE_COMPONENT_KINDS,
  PROFILE_KIND_LABELS,
  type ProfileComponent,
  type ProfileDocument,
} from "./profile.ts";
import type { ProfileSequence } from "./profileHistory.ts";

function reading(field: ProfileComponent, computed?: number | null) {
  const label = formatProfileValue(field, computed);
  const suffix =
    field.kind !== "derived" && field.value.type === "number" && field.unit && label ? " " + field.unit : "";
  return { text: label ? label + suffix : "Unset", score: profileScore(field, computed), set: !!label };
}
function readings(doc: ProfileDocument) {
  const computed = evaluateProfile(doc);
  return new Map(doc.components.map((f) => [f.id, reading(f, computed.get(f.id))]));
}

export function overviewFields(profile: ProfileDocument, baseline: ProfileDocument, comparison?: ProfileDocument) {
  const initial = readings(baseline);
  const current = profile === baseline ? initial : readings(profile);
  const compared = comparison === baseline ? initial : comparison ? readings(comparison) : null;
  return profile.components
    .filter((f) => !f.hidden && f.name.trim())
    .map((field) => {
      const now = current.get(field.id)!;
      const start = initial.get(field.id) ?? now;
      const prior = compared?.get(field.id);
      const scale = profileScale(field);
      const fraction = (n: number | null) =>
        scale && n !== null && n >= scale.min && n <= scale.max
          ? (100 * (n - scale.min)) / (scale.max - scale.min)
          : null;
      const delta =
        prior?.score != null && now.score != null ? Number((now.score - prior.score).toPrecision(12)) : null;
      return {
        field,
        now,
        start,
        prior,
        delta,
        scale,
        percent: fraction(now.score),
        marker: fraction(start.score),
        highlight: profileHighlight(field),
      };
    });
}
export type OverviewField = ReturnType<typeof overviewFields>[number];

export function overviewGroups(items: OverviewField[]) {
  return PROFILE_COMPONENT_KINDS.flatMap((kind) => {
    const groups = new Map<string, OverviewField[]>();
    for (const item of items) {
      if (item.field.kind !== kind) continue;
      const key = JSON.stringify([item.scale, item.field.unit, item.field.value.type]);
      const group = groups.get(key) ?? [];
      group.push(item);
      groups.set(key, group);
    }
    return [...groups.values()].map((rows) => ({ title: PROFILE_KIND_LABELS[kind], rows, scale: rows[0].scale }));
  });
}

export function highlightExplanation(item: OverviewField) {
  const { field, scale, highlight } = item;
  if (!scale || !field.bands || field.kind === "derived" || field.kind === "resource") return "";
  const { direction, low, high } = field.bands;
  const endpoint = (n: number) => scale.ranks?.[n - 1] ?? String(n);
  const lower = direction === "lower";
  return (
    (highlight ?? "Neutral") +
    " · " +
    (lower ? "Lower" : "Higher") +
    " is better. " +
    (lower ? "Strength" : "Weakness") +
    " at or below " +
    endpoint(low) +
    ", " +
    (lower ? "weakness" : "strength") +
    " at or above " +
    endpoint(high) +
    "."
  );
}

// One step per authored assignment, even if it repeats a value. Derived
// fields follow changes to their results rather than direct assignments.
export function fieldProgress(item: OverviewField, sequence: ProfileSequence, cutoff?: CalendarDate | null) {
  const id = item.field.id;
  let previous = item.start;
  return sequence.flatMap((row) => {
    const assigned = row.change.value.patches.some((p) => p.componentId === id);
    if (!assigned && item.field.kind !== "derived") return [];
    const field = row.after.components.find((c) => c.id === id);
    if (!field) return [];
    const after = reading(field, field.kind === "derived" ? evaluateProfile(row.after).get(id) : undefined);
    const before = previous;
    previous = after;
    if (!assigned && before.text === after.text) return [];
    const later = cutoff === null || (cutoff !== undefined && compareCalendarDates(row.date, cutoff) > 0);
    return [{ row, before, after, later }];
  });
}

export function progressPlot(item: OverviewField, steps: ReturnType<typeof fieldProgress>) {
  const scores = [item.start.score, ...steps.map((s) => s.after.score)];
  const known = scores.filter((n): n is number => n !== null && Number.isFinite(n));
  if (!known.length || !steps.length) return null;
  const min = item.scale?.min ?? Math.min(...known);
  const max = item.scale?.max ?? Math.max(...known);
  const points = scores.map((score, i) => {
    const x = ((i + 0.5) * 100) / scores.length;
    const y = score === null ? null : max === min ? 50 : (100 * (max - score)) / (max - min);
    return { x, y, later: i > 0 && steps[i - 1].later };
  });
  const segments = points.slice(1).map((point, i) => {
    const prev = points[i];
    // An unset interval has no connecting line.
    const d =
      prev.y === null ? "" : "M" + prev.x + " " + prev.y + " H" + point.x + (point.y === null ? "" : " V" + point.y);
    return { d, later: point.later };
  });
  return { min, max, points, segments };
}
