export const GREGORIAN_CALENDAR_ID = "gregorian";

export interface CalendarDate {
  /** Gregorian day on which a custom month begins. The authored date still has month precision. */
  anchorDay?: number;
  /** Gregorian default, or a world calendar entity id. Absolute values stay Gregorian. */
  calendar: string;
  year: number;
  month?: number;
  day?: number;
  /** Legacy editor fields; ignored by Gregorian serialization. */
  era?: "BCE" | "CE";
  hour?: number;
  minute?: number;
  second?: number;
  precision?: "year" | "month" | "day" | "hour" | "minute" | "second";
}

export function isGregorianCalendarId(calendarId: string | null | undefined): boolean {
  return !calendarId || calendarId === GREGORIAN_CALENDAR_ID;
}

function readCalendarId(value: unknown): string {
  return typeof value === "string" && value.trim() ? value.trim() : GREGORIAN_CALENDAR_ID;
}

/** Gregorian sort/compare year: BCE dates use negative years in ISO strings. */
export function signedGregorianYear(date: CalendarDate): number {
  if (date.era === "BCE" && date.year > 0) return -date.year;
  return date.year;
}

function normalizeEraYear(date: CalendarDate): CalendarDate {
  if (date.era === "BCE" && date.year < 0) return { ...date, year: -date.year };
  return date;
}

function gregorianIso(date: CalendarDate): string {
  const normalized = normalizeEraYear(date);
  const year = signedGregorianYear(normalized);
  const dateParts =
    normalized.precision === "year"
      ? [year]
      : normalized.precision === "month"
        ? [year, normalized.month]
        : [year, normalized.month, normalized.day];
  if (!dateParts.every((part) => typeof part === "number" && Number.isFinite(part))) return "";
  if (["year", "month", "day"].includes(normalized.precision ?? "day")) return dateParts.join("-");
  const timeParts =
    normalized.precision === "hour"
      ? [normalized.hour]
      : normalized.precision === "minute"
        ? [normalized.hour, normalized.minute]
        : [normalized.hour, normalized.minute, normalized.second];
  return timeParts.every((part) => typeof part === "number" && Number.isFinite(part))
    ? `${dateParts.join("-")}T${timeParts.join(":")}`
    : "";
}

export function parseCalendarDate(value: unknown): CalendarDate | null {
  if (value && typeof value === "object") {
    const date = value as Partial<CalendarDate>;
    if (typeof date.year === "number" && Number.isFinite(date.year)) {
      const era = date.era ?? "CE";
      const precision =
        date.precision ?? (date.day !== undefined ? "day" : date.month !== undefined ? "month" : "year");
      return {
        ...date,
        calendar: readCalendarId(date.calendar),
        era,
        year: era === "BCE" && date.year < 0 ? -date.year : date.year,
        precision,
      } as CalendarDate;
    }
  }
  if (typeof value !== "string") return null;
  const match = /^(-?\d+)(?:-(\d+)(?:-(\d+))?)?(?:T(\d+)(?::(\d+)(?::(\d+))?)?)?$/.exec(value.trim());
  if (!match) return null;
  const rawYear = Number(match[1]);
  const era: "BCE" | "CE" = rawYear < 0 ? "BCE" : "CE";
  const year = era === "BCE" ? -rawYear : rawYear;
  const precision = match[6]
    ? "second"
    : match[5]
      ? "minute"
      : match[4]
        ? "hour"
        : match[3]
          ? "day"
          : match[2]
            ? "month"
            : "year";
  return {
    calendar: GREGORIAN_CALENDAR_ID,
    era,
    year,
    precision,
    ...(match[2] ? { month: Number(match[2]) } : {}),
    ...(match[3] ? { day: Number(match[3]) } : {}),
    ...(match[4] ? { hour: Number(match[4]) } : {}),
    ...(match[5] ? { minute: Number(match[5]) } : {}),
    ...(match[6] ? { second: Number(match[6]) } : {}),
  };
}

// Legacy empty editors wrote these unpadded Gregorian defaults. Check the
// original representation before parsing erases the distinction from ISO.
const legacyDefaults = new Set(["1-1", "1-1-1"]);

export function isSentinelDateValue(value: unknown): boolean {
  if (typeof value === "string") return legacyDefaults.has(value.trim());
  const date = parseCalendarDate(value);
  return !!date && isGregorianCalendarId(date.calendar) && legacyDefaults.has(gregorianIso(date));
}

export function serializeCalendarDate(date: CalendarDate): string | CalendarDate {
  const iso = gregorianIso(date);
  if (!iso) return "";
  if (isGregorianCalendarId(date.calendar)) {
    // Distinguish an explicit first month/day without changing display labels.
    if (iso === "1-1") return "0001-01";
    if (iso === "1-1-1") return "0001-01-01";
    return iso;
  }
  return {
    calendar: date.calendar,
    year: date.year,
    era: date.era ?? "CE",
    precision: date.precision,
    ...(date.month !== undefined ? { month: date.month } : {}),
    ...(date.precision === "month" && date.anchorDay !== undefined ? { anchorDay: date.anchorDay } : {}),
    ...(date.day !== undefined ? { day: date.day } : {}),
    ...(date.hour !== undefined ? { hour: date.hour } : {}),
    ...(date.minute !== undefined ? { minute: date.minute } : {}),
    ...(date.second !== undefined ? { second: date.second } : {}),
  };
}

export function formatCalendarDate(value: unknown): string {
  const date = parseCalendarDate(value);
  if (!date) return typeof value === "string" && value ? value : "Undated";
  return gregorianIso(date) || "Undated";
}
