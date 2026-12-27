import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { setDisplayLanguage } from "../src/lib/i18n/index.ts";
import {
  groupQuickOpenItems,
  moveQuickOpenIndex,
  quickOpenCreation,
  quickOpenDestination,
  rankQuickOpenItems,
} from "../src/lib/quick-open/model.ts";

const items = [
  {
    id: "destination:lore",
    category: "Destinations",
    label: "Lore",
    description: "World reference workspace",
    keywords: ["library"],
    action: { kind: "destination", destination: "navigation:lore" },
  },
  {
    id: "entity:1",
    category: "Results",
    label: "Lorelai",
    description: "Person",
    action: { kind: "entity", entityId: "1" },
  },
  {
    id: "command:settings",
    category: "Commands",
    label: "Open Settings",
    description: "Application preferences",
    action: { kind: "command", command: "settings" },
  },
];

assert.deepEqual(
  rankQuickOpenItems(items, "lore").map((item) => item.id),
  ["destination:lore", "entity:1"],
  "label prefixes rank ahead of partial matches",
);
assert.equal(moveQuickOpenIndex(0, -1, 3), 2, "Arrow Up wraps to the final result");
assert.equal(moveQuickOpenIndex(2, 1, 3), 0, "Arrow Down wraps to the first result");
assert.equal(moveQuickOpenIndex(0, 1, 0), -1, "empty result sets have no active item");
assert.deepEqual(
  groupQuickOpenItems(items).map((group) => group.category),
  ["Results", "Destinations", "Commands"],
  "groups retain the product-defined order",
);

for (const [section, description, term] of [
  ["home", "Recent entries and workspaces", "recent activity"],
  ["lore", "People, places and factions", "cultures"],
  ["houses", "Family trees and lineages", "kinship"],
  ["timeline", "Events, eras and calendars", "chronology"],
  ["writing", "Manuscripts and reference pages", "beside the world"],
  ["language", "Writing systems, grammar and vocabulary", "sounds"],
  ["maps", "Canvases and physical worlds", "geographic links"],
]) {
  const item = { ...items[0], ...quickOpenDestination(section) };
  assert.equal(item.description, description);
  assert.deepEqual(rankQuickOpenItems([item], term), [item]);
  assert.deepEqual(rankQuickOpenItems([item], "workspace"), [item]);
}
const moduleName = "The Lantern · {0} / 海";
for (const [language, summary, formerTerm, createTerm] of [
  ["en", "Family trees and lineages", "kinship", "open focused creation"],
  ["ja", "家系図と血統", "血縁関係", "このテンプレートで作成"],
]) {
  setDisplayLanguage(language);
  const houses = { ...items[0], ...quickOpenDestination("houses") };
  const create = { ...items[0], ...quickOpenCreation(moduleName, ["custom-template"]) };
  assert.equal(houses.description, summary);
  assert.equal(create.description, moduleName, "extension label is opaque");
  for (const query of [createTerm, "custom-template", moduleName]) {
    assert.deepEqual(rankQuickOpenItems([houses, create], query), [create]);
  }
  assert.deepEqual(rankQuickOpenItems([houses, create], formerTerm), [houses]);
}
setDisplayLanguage("en");

const shell = await readFile(new URL("../src/routes/+page.svelte", import.meta.url), "utf8");
const quickOpen = await readFile(new URL("../src/lib/shell/QuickOpen.svelte", import.meta.url), "utf8");
const toolbar = await readFile(new URL("../src/lib/shell/GlobalToolbar.svelte", import.meta.url), "utf8");

assert.match(toolbar, /aria-label=\{\$messages\.workspace\.quickOpen\}/, "Quick Open keeps an accessible name");
assert.match(
  toolbar,
  /\$messages\.workspace\.quickOpen\} · \$\{quickOpenShortcut\}/,
  "Quick Open title uses the shortcut prop",
);
assert.doesNotMatch(toolbar, /global-search-label/, "the compact trigger has no visible Quick Open label");
assert.match(shell, /event\.key\.toLowerCase\(\)/, "global shortcuts normalize keyboard input");
assert.match(shell, /key === "k"/, "Cmd or Ctrl K opens Quick Open");
assert.match(shell, /key === "n"/, "Cmd or Ctrl N opens contextual creation");
assert.match(quickOpen, /ArrowDown/, "Quick Open supports arrow-key navigation");
assert.match(quickOpen, /aria-activedescendant/, "Quick Open exposes its active option accessibly");
assert.match(quickOpen, /trapModalTab/, "Quick Open traps focus while open");
assert.match(shell, /createDialogView/, "creation uses one progressive dialog state");
const gallery = await readFile(new URL("../src/lib/shell/TemplateGallery.svelte", import.meta.url), "utf8");
assert.match(shell, /groups=\{createGroups\(\)\}/, "the picker uses the enabled catalog");
assert.match(shell, /label: templateName\(option\)/, "template names follow the display language");
assert.match(shell, /description: templateDescription\(option\)/, "the picker uses the localized help");
assert.match(gallery, /role="searchbox"/, "the gallery has a labelled search box");
assert.match(shell, /trapModalTab\(event, createDialogElement\)/, "focus stays inside creation");
assert.match(shell, /requiredCreateFields/, "focused creation derives required fields from the template");
assert.match(shell, /optionalCreateFields/, "focused creation derives optional details separately");
assert.match(
  shell,
  /aria-expanded=\{createMoreDetailsOpen\}/,
  "optional fields use an accessible collapsed disclosure",
);
assert.match(shell, /onChoose=\{\(key\) => openFocusedCreate\(key\)/, "a choice opens the keyed creation form");
assert.doesNotMatch(
  shell,
  /showQuickCreate|requiresGuidedCreation/,
  "creation no longer branches into quick and guided modes",
);
assert.match(shell, /createWithOption/, "all creation routes share one commit path");
assert.match(shell, /context\.entities\.create/, "creation retains the module context atomic write boundary");
assert.match(shell, /returnFocus\?\.focus\(\)/, "creation restores focus when it closes");
assert.match(shell, /collectionQuery\.textSearch/, "collection-scoped search remains separate from Quick Open");
assert.match(shell, /project\.search\(term\)/, "Quick Open project results use the canonical search service");

console.log("Quick Open and creation contracts passed");
