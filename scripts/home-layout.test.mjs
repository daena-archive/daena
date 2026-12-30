import assert from "node:assert/strict";
import {
  defaultHome,
  homeActivity,
  homeKey,
  move,
  readHome,
  resetHome,
  saveHome,
} from "../src/lib/shell/home/layout.ts";

const keys = ["daena.writing:manuscript", "daena.lore:person", "daena.lore:place"];
const records = [..."ABCDEFG"];
for (const activity of [true, false]) {
  for (const resume of [true, false]) {
    for (const recent of [true, false]) {
      const layout = defaultHome(keys);
      layout.activity = activity;
      layout.sections[0].visible = resume;
      layout.sections[2].visible = recent;
      move(layout.sections, 2, 0);
      assert.equal(layout.sections[0].kind, "recent");
      for (const count of [0, 1, 7]) {
        const entries = records.slice(0, count);
        const rows = homeActivity(layout, entries);
        assert.equal(rows.latest, activity && resume ? entries[0] : undefined);
        assert.deepEqual(rows.edits, activity && recent ? entries.slice(resume ? 1 : 0, 6) : []);
      }
    }
  }
}

const storage = new Map();
let writes = 0;
globalThis.localStorage = {
  getItem: (key) => storage.get(key) ?? null,
  setItem(key, value) {
    writes++;
    storage.set(key, value);
  },
};
const root = "/a/Eldermere";
const layout = defaultHome(keys);
layout.sections[1].items = [
  { kind: "template", key: keys[2], label: "New port", icon: "anchor" },
  { kind: "template", key: "daena.lore:faction" },
];
layout.sections.unshift({
  kind: "buttons",
  id: "coast",
  title: "Coastal references",
  visible: true,
  icon: "compass",
  items: [
    { kind: "workspace", key: "maps", label: "Open atlas" },
    { kind: "entry", key: "mira-id" },
  ],
});
layout.sections.push({ kind: "note", id: "reminder", visible: true, text: "Check the tides.\n<plain text>" });
layout.activity = false;
assert.equal(saveHome(root, null, layout), null);
assert.equal(writes, 1);
const saved = readHome(root);
assert.deepEqual(saved.layout, layout);
assert.equal(readHome("/b/Eldermere").layout, null);
assert.equal(saveHome(root, null, defaultHome(keys)), "conflict");
const reset = resetHome(saved.layout, keys);
assert.deepEqual(reset.sections.at(-1), { ...layout.sections.at(-1), visible: false });
assert.deepEqual(reset.sections.slice(0, 3), defaultHome(keys).sections);
assert.deepEqual(readHome(root).layout, layout);
assert.equal(writes, 1);

for (const raw of [
  "{",
  "null",
  '{"version":2}',
  JSON.stringify({ ...layout, sections: [] }),
  JSON.stringify({ ...layout, sections: [...layout.sections, layout.sections[0]] }),
  saved.raw.replace('"workspace"', '"script"'),
  saved.raw.replace('"anchor"', '"__proto__"'),
]) {
  storage.set(homeKey(root), raw);
  assert.equal(readHome(root).issue, "invalid");
  assert.equal(storage.get(homeKey(root)), raw);
}
storage.set(homeKey(root), saved.raw);
localStorage.setItem = () => {
  throw new Error("quota");
};
assert.equal(saveHome(root, saved.raw, reset), "storage");
assert.deepEqual(readHome(root).layout, layout);
localStorage.getItem = () => {
  throw new Error("blocked");
};
assert.equal(readHome(root).issue, "storage");
console.log("Home activity, layout, note retention and local storage checks passed");
