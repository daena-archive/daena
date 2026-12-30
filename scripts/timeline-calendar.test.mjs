import assert from "node:assert/strict";
import {
  applyYearPreset,
  calendarDateToParts,
  calendarDivisions,
  calendarHasStructure,
  calendarSummary,
  computedYearLength,
  daysInCalendarMonth,
  DATE_FORMAT_GUIDE,
  DEFAULT_CALENDAR_ID,
  DEFAULT_DATE_FORMAT,
  emptyCalendarDefinition,
  formatCalendarParts,
  formatWithCalendar,
  gregorianPresetDefinition,
  isDefaultCalendarId,
  matchYearPreset,
  chronologyCompareOrdinal,
  normalizeCalendarDefinition,
  partsToCalendarDate,
  validateCalendarDefinition,
} from "../packages/modules/timeline/src/calendar.ts";

assert.equal(isDefaultCalendarId(undefined), true);
assert.equal(isDefaultCalendarId(DEFAULT_CALENDAR_ID), true);
assert.equal(isDefaultCalendarId("abc"), false);

const empty = emptyCalendarDefinition();
const jan = Date.UTC(2025, 0, 1);
const day = 86_400_000;
for (const [preset, length] of [
  ["ten-36", 36],
  ["twelve-30", 30],
  ["gregorian", 31],
]) {
  const calendar = applyYearPreset(preset, { ...empty, startingYear: 1, epoch: { year: 2025 } });
  const { ticks } = calendarDivisions(calendar, jan, jan + 180 * day, 660);
  assert.equal(ticks[1].time, jan + length * day);
  assert.equal(ticks[2].time, jan + (preset === "gregorian" ? 59 : length * 2) * day);
  for (const { time } of ticks) {
    const date = new Date(time);
    const parts = calendarDateToParts(
      { year: 2025, month: date.getUTCMonth() + 1, day: date.getUTCDate(), precision: "day" },
      calendar,
    );
    assert.equal(parts.day, 1);
  }
  assert.equal(calendarDivisions(calendar, jan - 2 * day, jan + 120 * day, 500).firstYear, 0);
  assert.equal(calendarDivisions(calendar, jan, jan + day, 660), null);
}
assert.equal(calendarHasStructure(empty), false);
assert.equal(computedYearLength(empty), null);
assert.equal(formatWithCalendar("842-3-17", empty), "842-3-17");
assert.ok(validateCalendarDefinition(empty).some((issue) => issue.level === "warning"));

const preset = gregorianPresetDefinition();
assert.equal(computedYearLength(preset), 365);
assert.equal(preset.months.length, 12);
assert.equal(preset.weekdays.length, 7);
assert.equal(matchYearPreset(preset), "gregorian");
assert.equal(daysInCalendarMonth(preset, 842, 1), 31);
assert.equal(daysInCalendarMonth(null, 2024, 2), 29);

const equalMonths = applyYearPreset("twelve-30", empty);
assert.equal(matchYearPreset(equalMonths), "twelve-30");
assert.equal(computedYearLength(equalMonths), 360);

const named = normalizeCalendarDefinition({
  months: [
    { name: "Deepwinter", days: 38 },
    { name: "Thaw", days: 31 },
    { name: "Bloom", days: 34 },
  ],
  weekdays: [{ name: "Dawn" }, { name: "Flame" }, { name: "River" }, { name: "Stone" }, { name: "Night" }],
  seasons: [{ name: "Long Winter", startMonth: 1, startDay: 1, endMonth: 2, endDay: 10 }],
  startingYear: 1,
  epoch: { year: 1, month: 1, day: 1 },
  dateFormat: "YYYY/MM/DD",
});
assert.equal(computedYearLength(named), 103);
assert.equal(matchYearPreset(named), "custom");
assert.ok(
  validateCalendarDefinition({ ...named, months: [{ ...named.months[0], days: 0 }] }).some(
    (issue) => issue.message === "Deepwinter must contain at least one day.",
  ),
);

const stored = partsToCalendarDate({ year: 2, month: 2, day: 1, precision: "day" }, named);
assert.equal(stored.calendar, "gregorian");
const roundTrip = calendarDateToParts(stored, named);
assert.equal(roundTrip?.year, 2);
assert.equal(roundTrip?.month, 2);
assert.equal(roundTrip?.day, 1);
assert.equal(formatWithCalendar(stored, named), "2/02/01");
// BCE custom-calendar dates keep their sign through storage and display as "<magnitude> BCE".
const bceStored = partsToCalendarDate({ year: -44, month: 2, day: 3, precision: "day" }, named);
assert.equal(calendarDateToParts(bceStored, named)?.year, -44);
assert.equal(formatWithCalendar(bceStored, named), "44/02/03 BCE");
assert.ok(chronologyCompareOrdinal(bceStored, named) < 0, "BCE ordinals sort before the epoch");
assert.equal(
  formatCalendarParts({ year: 842, month: 2, day: 3, precision: "day" }, { ...named, dateFormat: "D MMMM YYYY" }),
  "3 Thaw 842",
);
assert.match(calendarSummary({ ...named, months: [{ ...named.months[0], days: 1 }] }), /^1 month · 1 day · /);
assert.equal(calendarSummary(named).includes("103 days"), true);
assert.equal(calendarSummary(named).includes("YYYY/MM/DD"), true);

const yearOnly = partsToCalendarDate({ year: 842, precision: "year" }, named);
assert.equal(yearOnly.precision, "year");
assert.equal(calendarDateToParts(yearOnly, named)?.precision, "year");

const shifted = normalizeCalendarDefinition({
  months: [
    { name: "Frostwane", days: 30 },
    { name: "Thaw", days: 30 },
  ],
  startingYear: 1,
  epoch: { year: 1000, month: 1, day: 1 },
  dateFormat: DEFAULT_DATE_FORMAT,
});
const afterEpoch = partsToCalendarDate({ year: 1, month: 1, day: 1, precision: "day" }, shifted);
assert.equal(afterEpoch.year, 1000);
assert.equal(afterEpoch.month, 1);
assert.equal(afterEpoch.day, 1);

// Stored values keep Gregorian-anchored digits; ordinals are computed after mapping them
// into the calendar's own year space. Custom 2-2-1 of `named` (stored Gregorian 1-5-22) = 141.
assert.equal(
  chronologyCompareOrdinal(partsToCalendarDate({ year: 2, month: 2, day: 1, precision: "day" }, named), named),
  141,
);
assert.equal(chronologyCompareOrdinal("1-5-22", named), 141);
assert.equal(chronologyCompareOrdinal(partsToCalendarDate({ year: 2, precision: "year" }, named), named), 103);

assert.equal("primary" in normalizeCalendarDefinition({ primary: true, months: [] }), false);
assert.deepEqual(
  DATE_FORMAT_GUIDE.map((item) => item.token),
  ["YYYY", "YY", "MMMM", "MMM", "MM", "M", "DD", "D", "WWWW", "WWW", "SSSS"],
);

const { rangeLabel, chronologyCount } = await import("../packages/modules/timeline/src/event-utils.ts");
const lunar = {
  ...empty,
  epoch: { year: 2010, month: 1, day: 1 },
  months: Array.from({ length: 10 }, (_, i) => ({ name: i ? "Month " + (i + 1) : "Frost", days: 36 })),
};
assert.equal(rangeLabel({ startValue: "2010-1-1" }, lunar), "1 Frost 1");
assert.equal(rangeLabel({ startValue: { calendar: "lunar", year: 2010, month: 1, day: 1 } }, null), "2010-1-1");
assert.equal(chronologyCount(1, 0), "1 item");
assert.equal(chronologyCount(2, 0), "2 items");
const calendarErrors = (definition) =>
  validateCalendarDefinition(definition).filter((issue) => issue.level === "error");
for (const [year, day, valid] of [
  [2000, 28, true],
  [2000, 29, true],
  [2000, 31, false],
  [2001, 28, true],
  [2001, 29, false],
  [2001, 31, false],
]) {
  assert.equal(calendarErrors({ ...empty, epoch: { year, month: 2, day } }).length === 0, valid);
}
const winter = {
  ...empty,
  months: [
    { name: "Frost", days: 36 },
    { name: "Thaw", days: 20 },
  ],
  seasons: [{ name: "Winter", startMonth: 1, startDay: 36, endMonth: 2, endDay: 20 }],
};
assert.equal(calendarErrors(winter).length, 0);
winter.seasons[0].startDay = 37;
assert.match(calendarErrors(winter)[0].message, /Winter/);
winter.seasons[0].startDay = 36;
winter.months[1].days = 19;
assert.match(calendarErrors(winter)[0].message, /Winter/);
console.log("timeline calendar fixtures passed");
