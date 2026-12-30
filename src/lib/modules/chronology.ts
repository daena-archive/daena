import { compareCalendarDates, isGregorianCalendarId, parseCalendarDate } from "../date.ts";
import {
  calendarDateToParts,
  daysInCalendarMonth,
  partsToCalendarDate,
  type CalendarDefinition,
} from "../../../packages/modules/timeline/src/calendar.ts";
import {
  belongsToEraScope,
  dateOutsideEraBounds,
  resolveChronologyCalendarDefinition,
} from "../../../packages/modules/timeline/src/era-scope.ts";

export { belongsToEraScope, dateOutsideEraBounds, resolveChronologyCalendarDefinition };

export const ERA_RELATIONSHIP_TYPE = "during";
export const CALENDAR_ADOPTION_TYPE = "uses_calendar";
export const ERA_FIELD_KEY = "era";

export type SchemaFieldLike = {
  key: string;
  type: string;
  relationshipType?: string;
};

export type EraContext = {
  id: string;
  name: string;
  start: unknown;
  end: unknown;
  calendarIds: string[];
};

export function isEraRelationshipField(field: SchemaFieldLike): boolean {
  return (
    field.type === "relationship" && (field.relationshipType === ERA_RELATIONSHIP_TYPE || field.key === ERA_FIELD_KEY)
  );
}

export function isChronologyDateKey(key: string): boolean {
  return key === "startsAt" || key === "endsAt";
}

export function isChronologyPropertyField(field: SchemaFieldLike): boolean {
  return (field.type === "date" && isChronologyDateKey(field.key)) || isEraRelationshipField(field);
}

export function firstEraCalendarId(contexts: readonly EraContext[]): string | undefined {
  return contexts.map((context) => context.calendarIds[0]).find((id): id is string => Boolean(id));
}

// Expand partial dates in the author's calendar before comparing Gregorian anchors.
// A custom month can span two Gregorian months, even across a year boundary.
function rangeBoundary(value: unknown, latest: boolean, definitions: Readonly<Record<string, CalendarDefinition>>) {
  const date = parseCalendarDate(value);
  if (!date) return null;
  if (date.precision !== "year" && date.precision !== "month") return date;
  const calendar = isGregorianCalendarId(date.calendar) ? null : definitions[date.calendar];
  if (calendar === undefined) return null;
  const parts = calendarDateToParts(date, calendar);
  if (!parts) return null;
  const year = parts.year;
  const month = parts.month ?? (latest ? calendar?.months.length || 12 : 1);
  const day = latest ? daysInCalendarMonth(calendar, year, month) : 1;
  return partsToCalendarDate({ year, month, day, precision: "day" }, calendar);
}

export function chronologyRangeError(
  fields: Record<string, unknown>,
  definitions: Readonly<Record<string, CalendarDefinition>> = {},
): string {
  const start = rangeBoundary(fields.startsAt, false, definitions);
  const end = rangeBoundary(fields.endsAt, true, definitions);
  if (!start || !end) return "";
  // An end with no time can still include a timed start on the same day.
  const latest = { ...end, hour: end.hour ?? 23, minute: end.minute ?? 59, second: end.second ?? 59 };
  return compareCalendarDates(start, latest) > 0 ? "End date must be on or after the start date." : "";
}

export function chronologyWarnings(
  dates: readonly { label: string; value: unknown }[],
  eras: readonly EraContext[],
  calendarDefinitions: Readonly<Record<string, CalendarDefinition>> = {},
): string[] {
  const warnings: string[] = [];
  for (const date of dates) {
    if (!parseCalendarDate(date.value)) continue;
    for (const era of eras) {
      const calendarDefinition = resolveChronologyCalendarDefinition(date.value, era.calendarIds, calendarDefinitions);
      if (dateOutsideEraBounds(date.value, era.start, era.end, calendarDefinition)) {
        warnings.push(`${date.label} falls outside ${era.name}.`);
      }
    }
  }
  return warnings;
}
