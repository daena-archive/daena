import assert from "node:assert/strict";
import { hasMeaningfulDateValue, isEmptyFieldValue, isSentinelDateValue } from "../src/lib/fields/persistence.ts";
import {
  reversedDateRange,
  compareRuntimeTimestamps,
  compareCalendarDates,
  parseCalendarDate,
  serializeCalendarDate,
  signedGregorianYear,
} from "../src/lib/date.ts";
import { timelineDateAnchor } from "../packages/modules/timeline/src/projection.ts";
import { patchCalendarDate } from "../src/lib/date/dateField.ts";
import { calendarDateToParts } from "../packages/modules/timeline/src/calendar.ts";

assert.equal(isSentinelDateValue("1-1"), true);
assert.equal(isSentinelDateValue("1-1-1"), true);
assert.equal(isSentinelDateValue("1"), false);
assert.equal(isSentinelDateValue("842"), false);
assert.equal(isSentinelDateValue("842-3-17"), false);
assert.equal(isSentinelDateValue({ year: 1, month: 1, day: 1, precision: "day" }), true);
assert.equal(isSentinelDateValue({ year: 1, precision: "year" }), false);
assert.equal(hasMeaningfulDateValue("1"), true);
assert.equal(timelineDateAnchor(""), null);
const firstMonth = patchCalendarDate("1", { month: 1 }, null, "gregorian");
const firstDay = patchCalendarDate(firstMonth, { day: 1 }, null, "gregorian");
assert.equal(firstMonth, "0001-01");
assert.equal(firstDay, "0001-01-01");
for (const value of [firstMonth, firstDay, { calendar: "custom", year: 1, month: 1, day: 1 }]) {
  assert.ok(hasMeaningfulDateValue(value));
  assert.equal(timelineDateAnchor(value).date.toISOString().slice(0, 10), "0001-01-01");
}
assert.equal(serializeCalendarDate(parseCalendarDate(firstDay)), firstDay);
assert.equal(hasMeaningfulDateValue("1-1-1"), false);
assert.equal(hasMeaningfulDateValue("842-3"), true);
assert.equal(hasMeaningfulDateValue({ year: 842, precision: "year", calendar: "gregorian" }), true);

assert.equal(isEmptyFieldValue(""), true);
assert.equal(isEmptyFieldValue("  "), true);
assert.equal(isEmptyFieldValue("842"), false);

const bceParsed = parseCalendarDate("-44-3-15");
assert.equal(bceParsed?.era, "BCE");
assert.equal(bceParsed?.year, 44);
assert.equal(serializeCalendarDate(bceParsed), "-44-3-15");
assert.equal(signedGregorianYear(bceParsed), -44);
assert.equal(Math.sign(compareCalendarDates("-44", "44")), -1);
assert.equal(Math.sign(compareCalendarDates("44", "-44")), 1);

// BCE dates are meaningful and editable end to end: not sentinels, keep their sign in parts,
// and editing another part must not flip the era.
assert.equal(isSentinelDateValue("-1-1-1"), false);
assert.equal(hasMeaningfulDateValue("-1-1-1"), true);
assert.equal(calendarDateToParts(parseCalendarDate("-44-3-15"), null)?.year, -44);
assert.equal(patchCalendarDate("-44-3-15", { month: 5 }, null, "gregorian"), "-44-5-15");
assert.equal(patchCalendarDate("-44", { year: -50 }, null, "gregorian"), "-50");

assert.equal(patchCalendarDate("", { year: 842 }, null, "gregorian"), "842");
assert.equal(patchCalendarDate("842", { month: 3 }, null, "gregorian"), "842-3");
assert.equal(patchCalendarDate("", { month: 3 }, null, "gregorian"), null);

for (const partial of ["1500", "1500-6"]) {
  assert.equal(patchCalendarDate(partial, { hour: 12, precision: "hour" }, null, "gregorian"), null);
}
assert.equal(patchCalendarDate("1500-6-19", { hour: 12, precision: "hour" }, null, "gregorian"), "1500-6-19T12");
assert.equal(patchCalendarDate("1500", { day: 19 }, null, "gregorian"), null);
const lunar = {
  months: Array.from({ length: 10 }, () => ({ days: 36 })),
  weekdays: [],
  seasons: [],
  startingYear: 1,
  epoch: { year: 2010, month: 1, day: 1 },
};
for (const month of [0, 13, 2.5]) assert.equal(patchCalendarDate("2026-2-28", { month }, null, "gregorian"), null);
assert.equal(patchCalendarDate("2026", { month: 11 }, lunar, "lunar"), null);
const frost = patchCalendarDate("", { year: 4, month: 1 }, lunar, "lunar");
const full = patchCalendarDate(frost, { day: 5 }, lunar, "lunar");
for (const month of [frost, patchCalendarDate(full, { precision: "month" }, lunar, "lunar")]) {
  const stored = serializeCalendarDate(parseCalendarDate(JSON.parse(JSON.stringify(month))));
  assert.equal(stored.day, undefined);
  assert.equal(stored.anchorDay, 16);
  assert.equal(timelineDateAnchor(stored).date.toISOString().slice(0, 10), "2012-12-16");
  const parts = calendarDateToParts(stored, lunar);
  assert.deepEqual([parts.year, parts.month, parts.day, parts.precision], [4, 1, undefined, "month"]);
  assert.equal(patchCalendarDate(month, { hour: 9, precision: "hour" }, lunar, "lunar"), null);
}
assert.equal(patchCalendarDate(full, { year: -2 }, lunar, "lunar"), null);
assert.equal(
  calendarDateToParts(patchCalendarDate(full, { year: -2 }, { ...lunar, allowNegativeYears: true }, "lunar"), lunar)
    .year,
  -2,
);
assert.equal(patchCalendarDate("2025-2", { day: 30 }, null, "gregorian"), null);
assert.equal(patchCalendarDate("2024-2", { day: 29 }, null, "gregorian"), "2024-2-29");
assert.equal(patchCalendarDate("2025-1-31", { month: 2 }, null, "gregorian"), null);
// Imported ISO timestamps and native nanoseconds can coexist in a project.
assert.equal(compareRuntimeTimestamps("1970-01-01T00:00:01Z", "1000000000"), 0);
assert.ok(compareRuntimeTimestamps("1000000001", "1970-01-01T00:00:01Z") > 0);
assert.equal(reversedDateRange("1900", "1880"), true);
assert.equal(reversedDateRange("1900-12", "1900"), false);
assert.equal(reversedDateRange("1900", ""), false);
assert.equal(reversedDateRange("1900-1-2", "1900-1-1"), true);
console.log("date field persistence checks passed");
