import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  appearanceLabel,
  buildManuscriptOutline,
  collectOutlineIds,
  collectPartOfEdges,
  containmentNames,
  defaultExpandedOutlineIds,
  isManuscriptType,
  MANUSCRIPT_OUTLINE_CAP,
  outlineHasNesting,
  outlinePathIds,
  outlineRole,
  outlineRoleLabel,
  paginateOutlineRoots,
  parentByChild,
  partOfEdgesFromRelationships,
  WRITING_FEATURES,
  WRITING_PART_OF,
} from "../src/lib/writing/outline.ts";
import { en } from "../src/lib/i18n/en.ts";
import { collectionPageRange } from "../src/lib/modules/workspace.ts";
import { contributedRelationshipFields } from "../src/lib/modules/contributed-fields.ts";

const series = { id: "series", name: "The Cycle", entity_type: "daena.writing:manuscript" };
const book = { id: "book", name: "Book 1", entity_type: "daena.writing:manuscript" };
const ch4 = { id: "ch4", name: "Chapter 4", entity_type: "daena.writing:manuscript" };
const ch6 = { id: "ch6", name: "Chapter 6", entity_type: "daena.writing:manuscript" };
const sketch = { id: "sketch", name: "Napkin idea", entity_type: "daena.writing:manuscript" };

const edges = partOfEdgesFromRelationships([
  { id: "e1", source_id: "book", target_id: "series", relationship_type: WRITING_PART_OF, metadata: '{"order":1}' },
  { id: "e2", source_id: "ch4", target_id: "book", relationship_type: WRITING_PART_OF, metadata: { order: 4 } },
  { id: "e3", source_id: "ch6", target_id: "book", relationship_type: WRITING_PART_OF, metadata: { order: 6 } },
]);

const nested = buildManuscriptOutline([series, book, ch4, ch6, sketch], [], edges);
assert.equal(outlineHasNesting(nested), true);
assert.deepEqual(
  nested.map((node) => node.id),
  ["series", "sketch"],
);
assert.equal(nested[0].children[0].id, "book");
assert.deepEqual(
  nested[0].children[0].children.map((node) => node.id),
  ["ch4", "ch6"],
);

const flat = buildManuscriptOutline([sketch], [], []);
assert.equal(outlineHasNesting(flat), false);
assert.deepEqual(
  flat.map((node) => node.id),
  ["sketch"],
);

const childOnOtherPage = buildManuscriptOutline([ch4], [book, series], edges);
assert.equal(childOnOtherPage[0].id, "series");
assert.equal(childOnOtherPage[0].children[0].id, "book");
assert.equal(childOnOtherPage[0].children[0].children[0].id, "ch4");

const splitPages = buildManuscriptOutline([ch4, sketch], [book, series], edges);
assert.deepEqual(
  splitPages.map((node) => node.id),
  ["sketch", "series"],
);

const duplicateEdges = buildManuscriptOutline([series, book, ch4], [], [...edges, ...edges]);
assert.deepEqual(
  duplicateEdges[0].children[0].children.map((node) => node.id),
  ["ch4"],
);

const rootOrder = buildManuscriptOutline([sketch, ch4, series, book], [], edges);
assert.deepEqual(
  rootOrder.map((node) => node.id),
  ["sketch", "series"],
);

assert.equal(outlineRole(nested[0], false), "series");
assert.equal(outlineRole(nested[0].children[0], true), "book");
assert.equal(outlineRole(nested[0].children[0].children[0], true), "chapter");
assert.equal(outlineRole(flat[0], false), "manuscript");
assert.equal(outlineRoleLabel(nested[0], false), "Series");

assert.equal(en.workspace.count(0, "entry", "entries"), "0 entries");
assert.equal(en.workspace.count(1, "entry", "entries"), "1 entry");
assert.equal(en.workspace.count(1, "manuscript", "manuscripts"), "1 manuscript");
assert.equal(en.workspace.count(2, "reference page", "reference pages"), "2 reference pages");
assert.equal(en.workspace.count(1, "atlas", "atlases"), "1 atlas");
assert.equal(en.workspace.count(1, "series", "series"), "1 series");
const roots = [...nested, ...flat];
for (const total of [0, 1, 2, 3]) {
  const expected = total <= 2 ? null : "1–2 of 3";
  const page = { total, offset: 0, items: roots.slice(0, Math.min(total, 2)) };
  assert.equal(collectionPageRange(page, 2), expected);
  const outline = paginateOutlineRoots(roots.slice(0, total), 0, 2);
  assert.equal(collectionPageRange(outline, 2), expected, "descendants do not create another page");
}
assert.equal(collectionPageRange(paginateOutlineRoots(roots, 1, 2), 2), "3–3 of 3");

const paged = paginateOutlineRoots(nested, 0, 1);
assert.deepEqual(
  paged.items.map((node) => node.id),
  ["series"],
);
assert.equal(paged.total, 2);
assert.equal(paged.hasMore, true);
assert.deepEqual(
  paginateOutlineRoots(nested, 1, 1).items.map((node) => node.id),
  ["sketch"],
);

const expanded = defaultExpandedOutlineIds(nested);
assert.equal(expanded.has("series"), true);
assert.equal(expanded.has("book"), false);
assert.deepEqual(outlinePathIds(nested, "ch4"), ["series", "book", "ch4"]);
assert.equal(collectOutlineIds(nested).size, 5);
assert.equal(MANUSCRIPT_OUTLINE_CAP, 2000);

const names = new Map([
  ["series", "The Cycle"],
  ["book", "Book 1"],
  ["ch4", "Chapter 4"],
]);
assert.equal(appearanceLabel(containmentNames("ch4", parentByChild(edges), names)), "The Cycle · Book 1 · Chapter 4");

assert.equal(isManuscriptType("daena.writing:manuscript"), true);
assert.equal(isManuscriptType("daena.lore:person"), false);

const queried = await collectPartOfEdges(["book"], async (ids) =>
  edges.filter((edge) => ids.includes(edge.sourceId) || ids.includes(edge.targetId)),
);
assert.equal(queried.length >= 2, true);

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const lore = JSON.parse(readFileSync(join(root, "packages/modules/lore/manifest.json"), "utf8"));
const writing = JSON.parse(readFileSync(join(root, "packages/modules/writing/manifest.json"), "utf8"));
const writingEnabled = { ...writing, enabled: true };
const person = "daena.lore:person";
const types = new Set([
  person,
  "daena.lore:place",
  "daena.lore:faction",
  "daena.lore:artifact",
  "daena.lore:culture",
  "daena.lore:concept",
  "manuscript",
  "daena.writing:manuscript",
]);
const onPerson = contributedRelationshipFields(lore, person, [lore, writingEnabled], types);
assert.equal(
  onPerson.some((field) => field.key === "appearances" && field.relationshipType === WRITING_FEATURES),
  true,
  "Lore people receive Writing appearances",
);
const onManuscript = contributedRelationshipFields(writingEnabled, "manuscript", [writingEnabled], types);
const keys = onManuscript.filter((field) => field.type === "relationship").map((field) => field.key);
assert.equal(keys.includes("parent"), true);
assert.equal(keys.includes("contents"), true);
assert.equal(keys.includes("revises"), true);
assert.equal(keys.includes("features"), true);
assert.equal(writing.migrations[0].id, "writing-v1");
assert.equal(writing.version, "0.1.0");

const pane = readFileSync(join(root, "src/lib/shell/CollectionPane.svelte"), "utf8");
assert.match(pane, /groupedAriaLabel/);
assert.match(pane, /\$messages\.workspace\.groupedByType/);
const shell = readFileSync(join(root, "src/routes/+page.svelte"), "utf8");
const locationView = readFileSync(join(root, "src/lib/location/LocationView.svelte"), "utf8");
const locationStore = readFileSync(join(root, "src/lib/location/location-store.svelte.ts"), "utf8");
assert.match(shell, /manuscriptStructureMode/);
assert.match(locationView, /\$messages\.workspace\.groupedByStructure/);
assert.match(locationStore, /listManuscriptOutlineSummaries/);
assert.match(locationView, /outlineRoleLabel/);
assert.match(locationView, /manuscriptPathLabels/);
assert.doesNotMatch(shell, /showManuscriptOutline/);

console.log("writing outline and contribution checks passed");
