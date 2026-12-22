import assert from "node:assert/strict";
import {
  buildFieldContributions,
  discoverTimelineFieldSpecs,
  timelineDateAnchor,
} from "../packages/modules/timeline/src/projection.ts";
import { formatAxisDate, formatMinorTick, singlePointWindow } from "../packages/modules/timeline/src/event-utils.ts";
import { normalizeCalendarDefinition } from "../packages/modules/timeline/src/calendar.ts";

const landfall = { startValue: "1850-12-31", start: new Date("1850-12-31T00:00:00Z"), end: null };
const timed = { startValue: "1850-12-31T12:30:00", start: new Date("1850-12-31T12:30:00Z"), end: null };
assert.deepEqual(singlePointWindow([landfall]), {
  start: new Date("1850-12-27T12:00:00Z"),
  end: new Date("1851-01-03T12:00:00Z"),
});
assert.deepEqual(singlePointWindow([timed]), {
  start: new Date("1850-12-31T09:30:00Z"),
  end: new Date("1850-12-31T15:30:00Z"),
});
assert.equal(singlePointWindow([landfall, timed]), null);
assert.equal(singlePointWindow([{ ...landfall, end: timed.start }]), null);
assert.equal(singlePointWindow([]), null);
assert.equal(formatMinorTick(landfall.start, null, "day"), "12-31");
assert.equal(formatMinorTick(timed.start, null, "hour"), "12:30");
const named = normalizeCalendarDefinition({ months: [{ name: "Frost", days: 30 }] });
assert.ok(named?.months.length);
for (const calendar of [null, named]) {
  const at = new Date("2026-12-31T14:00:00.000Z");
  for (const [scale, ms] of [
    ["hour", 3600000],
    ["minute", 60000],
    ["second", 1000],
    ["millisecond", 1],
  ]) {
    assert.notEqual(
      formatMinorTick(at, calendar, scale),
      formatMinorTick(new Date(at.getTime() + ms), calendar, scale),
    );
    assert.notEqual(formatAxisDate(at, calendar, scale), formatAxisDate(new Date(at.getTime() + ms), calendar, scale));
  }
}

const loreManifest = {
  id: "daena.lore",
  schemas: [
    {
      namespace: "lore",
      entityTypes: ["person", "artifact"],
      fields: [
        {
          key: "birth",
          label: "Birth",
          type: "date",
          entityTypes: ["person"],
          shared: true,
          timeline: { role: "start", group: "life", label: "Born", layer: "lifelines" },
        },
        {
          key: "death",
          label: "Death",
          type: "date",
          entityTypes: ["person"],
          shared: true,
          timeline: { role: "end", group: "life", label: "Died", layer: "lifelines" },
        },
        {
          key: "discovered",
          label: "Discovered",
          type: "date",
          shared: true,
          timeline: { role: "point", layer: "dates" },
        },
        { key: "privateDate", label: "Private", type: "date", shared: false },
        { key: "unlistedDate", label: "Unlisted", type: "date", shared: true },
      ],
    },
  ],
};

const specs = discoverTimelineFieldSpecs([loreManifest], "daena.timeline");
assert.deepEqual(
  specs.map(({ key, role, layer }) => ({ key, role, layer })),
  [
    { key: "discovered", role: "point", layer: "dates" },
    { key: "birth", role: "start", layer: "lifelines" },
    { key: "death", role: "end", layer: "lifelines" },
  ],
);

const person = { id: "person-1", name: "Aven", type: "person" };
const record = (key, value) => ({ entityId: person.id, namespace: "lore", key, value, revision: "1" });

const birthOnly = buildFieldContributions(person, [record("birth", "42")], specs);
assert.equal(birthOnly.length, 1);
assert.equal(birthOnly[0].layer, "lifelines");
assert.equal(birthOnly[0].pointRole, "start");
assert.equal(birthOnly[0].startLabel, "Born");
assert.equal(birthOnly[0].endValue, undefined);

const deathOnly = buildFieldContributions(person, [record("death", "81-4")], specs);
assert.equal(deathOnly.length, 1);
assert.equal(deathOnly[0].pointRole, "end");
assert.equal(deathOnly[0].startLabel, "Died");
assert.equal(deathOnly[0].endValue, undefined);

const fullLife = buildFieldContributions(person, [record("birth", "42"), record("death", "81-4")], specs);
assert.equal(fullLife.length, 1);
assert.equal(fullLife[0].pointRole, undefined);
assert.equal(fullLife[0].startValue, "42");
assert.equal(fullLife[0].endValue, "81-4");
assert.equal(fullLife[0].startLabel, "Born");
assert.equal(fullLife[0].endLabel, "Died");

const withProjectDate = buildFieldContributions(
  person,
  [record("birth", "42"), record("discovered", "60-2-3"), record("privateDate", "70"), record("unlistedDate", "75")],
  specs,
);
assert.equal(
  withProjectDate.some((item) => item.layer === "dates" && item.startLabel === "Discovered"),
  true,
);
assert.equal(
  withProjectDate.some((item) => item.startLabel === "Private"),
  false,
);
assert.equal(
  withProjectDate.some((item) => item.startLabel === "Unlisted"),
  false,
);
assert.equal(
  specs.some((s) => s.key === "unlistedDate"),
  false,
);

const yearOnly = timelineDateAnchor({ calendar: "calendar-1", year: 42, precision: "year" });
assert.equal(yearOnly?.date.getUTCFullYear(), 42);
assert.equal(yearOnly?.date.getUTCMonth(), 0);
assert.equal(yearOnly?.date.getUTCDate(), 1);
assert.equal(yearOnly?.source.calendar, "calendar-1");
assert.equal(yearOnly?.source.precision, "year");

// BCE values anchor before the common era (stored as magnitude + era, anchored via signed year).
const bceAnchor = timelineDateAnchor("-44-3-15");
assert.equal(bceAnchor?.date.getUTCFullYear(), -44);
assert.equal(bceAnchor?.date.getUTCMonth(), 2);
assert.equal(bceAnchor?.date.getUTCDate(), 15);
const bceObjectAnchor = timelineDateAnchor({ era: "BCE", year: 44, month: 3, day: 15, precision: "day" });
assert.equal(bceObjectAnchor?.date.getTime(), bceAnchor?.date.getTime());

console.log("timeline field projection fixtures passed");
