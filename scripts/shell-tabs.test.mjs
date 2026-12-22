import assert from "node:assert/strict";
import { houseTreeTabPresentation, inactiveTabLabels } from "../src/lib/shell/breadcrumbs.ts";
import { setDisplayLanguage } from "../src/lib/i18n/index.ts";
import {
  TAB_GROUP_LIMIT,
  TABS_STATE_VERSION,
  activateRelativeTab,
  activateTab,
  activateTabAt,
  activeGroup,
  activeTab,
  assertTabsInvariants,
  canReopenClosedTab,
  closeAllTabs,
  closeOtherTabs,
  closeTab,
  closeTabsForEntity,
  closeTabsToRight,
  conflictingEntryGroup,
  createTabsState,
  discardTab,
  duplicateTab,
  findTab,
  findTabByIdentity,
  focusGroup,
  mostRecentTabForSection,
  moveTab,
  moveTabToGroup,
  openTab,
  openTabToSide,
  parseTabsState,
  pruneTabs,
  reopenClosedTab,
  sameLiveEntry,
  serializeTabsState,
  setSplitRatio,
  setTabPinned,
  tabIdentity,
  tabsStorageKey,
  updateTab,
} from "../src/lib/navigation/tabs.ts";
import {
  emptyShellNavigationHistory,
  recordShellLocation,
  shellHistoryBack,
  shellHistoryForward,
} from "../src/lib/navigation/history.ts";

function deepFreeze(value) {
  if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const key of Object.keys(value)) deepFreeze(value[key]);
  }
  return value;
}

function check(state) {
  assertTabsInvariants(state);
  return state;
}

function tabIds(state) {
  return activeGroup(state).tabs.map((tab) => tab.id);
}

function tabFor(id, location, extra = {}) {
  return { id, location, title: id, icon: homeIcon, ...extra };
}

function shellTab(id, location, extra = {}) {
  return {
    id,
    location,
    history: { back: [], forward: [] },
    pinned: false,
    title: id,
    icon: homeIcon,
    lastActiveAt: 0,
    ...extra,
  };
}

function stripOf(tabs, activeTabId, closed = []) {
  return {
    version: TABS_STATE_VERSION,
    splitRatio: 0.5,
    groups: [{ id: "main", tabs, activeTabId }],
    activeGroupId: "main",
    closed,
  };
}

const home = { kind: "home" };
const homeIcon = { kind: "home" };
const loreIcon = { kind: "section", section: "lore" };
const collection = {
  query: {
    textSearch: "",
    sortField: "updated_at",
    sortDir: "desc",
    pageSize: 25,
    page: 0,
    excludedTypes: [],
    viewMode: "grouped",
  },
  expandedGroups: [],
  scrollTop: 0,
};
const panes = {
  collectionWidth: 245,
  contentWidth: 640,
  inspectorWidth: 270,
  viewportWidth: 1440,
};
function loreAt(entityId, view = "library") {
  return {
    kind: "workspace",
    section: "lore",
    view,
    entityId,
    writingView: "manuscripts",
    timelineView: "events",
    collection,
    panes,
    surfaceScrollTop: 0,
  };
}
const loreAria = loreAt("aria-venn");
const loreBran = loreAt("bran-hollis");
const loreGraph = loreAt(null, "graph");
const writing = {
  kind: "workspace",
  section: "writing",
  view: "manuscripts",
  entityId: null,
  writingView: "manuscripts",
  timelineView: "events",
  collection,
  panes,
  surfaceScrollTop: 0,
};
const plugin = {
  kind: "plugin",
  key: "daena.example:main",
  section: "lore",
  entityId: null,
  surfaceScrollTop: 0,
};

// Inactive tabs use their own saved trail after restart, including pins and views with no entry.
{
  const saved = [
    shellTab("library", loreAria, {
      title: "Old",
      pinned: true,
      icon: { kind: "entity", section: "lore", entityType: "person" },
    }),
    shellTab("wiki", loreAt("aria-venn", "wiki"), {
      title: "Old",
      icon: { kind: "entity", section: "lore", entityType: "person" },
    }),
    shellTab("graph", loreGraph, { title: "Lore library · Graph", icon: loreIcon }),
    shellTab("plugin", plugin, { title: "Dice · Roller", icon: { kind: "plugin", key: plugin.key } }),
    shellTab(
      "tree",
      { ...writing, section: "houses", view: "tree", entityId: "a" },
      {
        title: "Houses · Tree",
        icon: { kind: "section", section: "houses" },
      },
    ),
    shellTab("home", home),
  ];
  const restored = parseTabsState(serializeTabsState(stripOf(saved, "home")));
  const [library, wikiTab, graph, tool, tree] = activeGroup(restored).tabs;
  const inactiveTabTooltip = (...args) => inactiveTabLabels(...args).tooltip;
  const projection = {
    location: { ...writing, section: "timeline", view: "timeline" },
    icon: { kind: "section", section: "timeline" },
  };
  setDisplayLanguage("ja");
  if (process.env.DAENA_CHECK_TRANSLATIONS) {
    assert.deepEqual(inactiveTabLabels(projection, "Timeline"), { title: "年表", tooltip: "年表" });
  }
  assert.equal(inactiveTabLabels(library, "Timeline").title, "Timeline", "preserve author names");
  setDisplayLanguage("en");
  assert.deepEqual(inactiveTabLabels(projection, "年表"), { title: "Timeline", tooltip: "Timeline" });
  assert.equal(inactiveTabTooltip(library, "Renamed"), "Lore library / Renamed");
  assert.equal(inactiveTabTooltip(wikiTab, "Renamed"), "Lore library / Wiki / Renamed");
  assert.equal(inactiveTabTooltip(graph, graph.title), "Lore library / Graph");
  assert.equal(inactiveTabTooltip(tool, tool.title), "Lore library / Dice · Roller");
  assert.equal(inactiveTabTooltip(activeTab(restored), "Home"), "Home");
  const entry = (section, view) => ({ location: { ...writing, section, view }, icon: { kind: "entity", section } });
  assert.equal(
    inactiveTabTooltip(entry("writing", "reference"), "Beta", "Reference"),
    "Writing Studio / Reference pages / Beta",
  );
  assert.equal(inactiveTabTooltip(entry("writing", "custom"), "Beta", "Letters"), "Writing Studio / Letters / Beta");
  assert.equal(inactiveTabTooltip(entry("timeline", "events"), "Beta", "Events"), "Timeline / Events / Beta");
  const houses = [{ id: "a", name: "Renamed House", entity_type: "daena.houses:house" }];
  assert.deepEqual(houseTreeTabPresentation(tree.location, houses), {
    title: "Renamed House",
    tooltip: "Houses / Tree / Renamed House",
    icon: { kind: "entity", section: "houses", entityType: "daena.houses:house" },
  });
  assert.equal(
    inactiveTabTooltip({ location: { ...plugin, section: "maps" }, icon: { kind: "entity" } }, "Beta"),
    "Maps / Beta",
  );
}
const settingsGeneral = { kind: "settings", section: "general" };
const settingsAdvanced = { kind: "settings", section: "advanced" };
const project = { kind: "project", section: "snapshots" };
const replacement = tabFor("replacement", home);

// create

let state = check(createTabsState(tabFor("home", home), "main", 1000));
assert.equal(state.groups.length, 1, "create yields one group");
assert.equal(state.groups[0].tabs.length, 1, "create yields one tab");
assert.equal(activeTab(state).id, "home", "the first tab is active");
assert.equal(activeTab(state).lastActiveAt, 1000, "the first tab records its activation time");
assert.equal(state.activeGroupId, "main");

// openTab placement and activation

state = check(openTab(deepFreeze(state), tabFor("aria", loreAria), 2000));
assert.deepEqual(tabIds(state), ["home", "aria"]);
assert.equal(activeTab(state).id, "aria", "an opened tab is activated by default");
assert.equal(activeTab(state).lastActiveAt, 2000);

state = check(activateTab(deepFreeze(state), "home", 2500));
state = check(openTab(deepFreeze(state), tabFor("bran", loreBran), 3000));
assert.deepEqual(tabIds(state), ["home", "bran", "aria"], "a new tab opens directly after the active tab");
assert.equal(activeTab(state).id, "bran");

const kept = check(openTab(deepFreeze(state), tabFor("graph", loreGraph), 3500, { activate: false }));
assert.deepEqual(tabIds(kept), ["home", "bran", "graph", "aria"], "activate false still inserts after the active tab");
assert.equal(activeTab(kept).id, "bran", "activate false keeps the active tab");
assert.equal(findTab(kept, "graph").tab.lastActiveAt, 0, "an inactive new tab has lastActiveAt 0");
assert.equal(openTab(kept, tabFor("aria", loreAria), 4000), kept, "a duplicate id returns the same state");

// openTab with pinned tabs

let pinned = check(createTabsState(tabFor("home", home, { pinned: true }), "main", 1000));
pinned = check(openTab(deepFreeze(pinned), tabFor("aria", loreAria), 2000));
assert.deepEqual(
  tabIds(pinned),
  ["home", "aria"],
  "an unpinned tab opened from a pinned tab starts the unpinned region",
);
pinned = check(openTab(deepFreeze(pinned), tabFor("pin-bran", loreBran, { pinned: true }), 2100));
assert.deepEqual(tabIds(pinned), ["home", "pin-bran", "aria"], "a pinned tab goes to the end of the pinned region");
pinned = check(activateTab(deepFreeze(pinned), "home", 2200));
pinned = check(openTab(deepFreeze(pinned), tabFor("writing", writing), 2300));
assert.deepEqual(
  tabIds(pinned),
  ["home", "pin-bran", "writing", "aria"],
  "with a pinned tab active, an unpinned tab goes after the whole pinned region",
);
pinned = check(activateTab(deepFreeze(pinned), "aria", 2400));
pinned = check(openTab(deepFreeze(pinned), tabFor("pin-graph", loreGraph, { pinned: true }), 2500));
assert.deepEqual(
  tabIds(pinned),
  ["home", "pin-bran", "pin-graph", "writing", "aria"],
  "a pinned tab opened from an unpinned tab still goes to the end of the pinned region",
);

// openTab at the end

const middleActive = check(
  stripOf([shellTab("p", home, { pinned: true }), shellTab("a", loreAria), shellTab("b", loreBran)], "a"),
);
const atEnd = check(openTab(deepFreeze(middleActive), tabFor("new", writing), 100, { position: "end" }));
assert.deepEqual(tabIds(atEnd), ["p", "a", "b", "new"], "position end adds after the last tab");
assert.equal(activeTab(atEnd).id, "new");
const pinnedActive = check(stripOf(middleActive.groups[0].tabs, "p"));
assert.deepEqual(
  tabIds(check(openTab(deepFreeze(pinnedActive), tabFor("new", writing), 100, { position: "end" }))),
  ["p", "a", "b", "new"],
  "position end ignores a pinned active tab",
);
assert.deepEqual(
  tabIds(check(openTab(deepFreeze(middleActive), tabFor("pin", writing, { pinned: true }), 100, { position: "end" }))),
  ["p", "pin", "a", "b"],
  "a pinned tab still goes to the end of the pinned region",
);
assert.deepEqual(
  tabIds(check(openTab(deepFreeze(middleActive), tabFor("next", writing), 100))),
  ["p", "a", "next", "b"],
  "the default still opens right after the active tab",
);

// activateTab

state = check(activateTab(deepFreeze(kept), "graph", 5000));
assert.equal(activeTab(state).id, "graph");
assert.equal(findTab(state, "graph").tab.lastActiveAt, 5000, "activation sets lastActiveAt");
assert.equal(activateTab(state, "missing", 6000), state, "an unknown tab id returns the same state");

// closeTab

const strip = stripOf(
  [shellTab("a", loreAria), shellTab("b", loreBran), shellTab("c", writing), shellTab("d", loreGraph)],
  "b",
);
let closedMiddle = check(closeTab(deepFreeze(strip), "b", 7000, replacement));
assert.deepEqual(tabIds(closedMiddle), ["a", "c", "d"]);
assert.equal(activeTab(closedMiddle).id, "c", "closing the active middle tab activates its right neighbour");
assert.equal(findTab(closedMiddle, "c").tab.lastActiveAt, 7000);
assert.deepEqual(
  closedMiddle.closed.map((tab) => tab.id),
  ["b"],
);

let closedLast = check(closeTab(deepFreeze(stripOf(strip.groups[0].tabs, "d")), "d", 7000, replacement));
assert.equal(activeTab(closedLast).id, "c", "closing the active last tab activates its left neighbour");
assert.deepEqual(
  closedLast.closed.map((tab) => tab.id),
  ["d"],
);

let closedInactive = check(closeTab(deepFreeze(strip), "d", 7000, replacement));
assert.equal(activeTab(closedInactive).id, "b", "closing an inactive tab keeps the active tab");
assert.deepEqual(tabIds(closedInactive), ["a", "b", "c"]);

const onlyTab = check(stripOf([shellTab("a", loreAria)], "a"));
const replaced = check(closeTab(deepFreeze(onlyTab), "a", 8000, replacement));
assert.deepEqual(tabIds(replaced), ["replacement"], "closing the only tab yields the replacement");
assert.equal(activeTab(replaced).id, "replacement");
assert.equal(activeTab(replaced).lastActiveAt, 8000);
assert.deepEqual(
  replaced.closed.map((tab) => tab.id),
  ["a"],
);

let capped = check(
  stripOf(
    [shellTab("keep", home), ...Array.from({ length: 12 }, (_, index) => shellTab(`t${index}`, loreAt(String(index))))],
    "keep",
  ),
);
for (let index = 0; index < 12; index += 1) {
  capped = check(closeTab(deepFreeze(capped), `t${index}`, 9000 + index, replacement));
}
assert.equal(capped.closed.length, 10, "the closed stack is capped at ten");
assert.deepEqual(
  capped.closed.map((tab) => tab.id),
  Array.from({ length: 10 }, (_, index) => `t${index + 2}`),
  "the two oldest closed tabs are dropped and the newest is last",
);
assert.equal(activeTab(capped).id, "keep", "closing inactive tabs keeps the active tab");

const twoGroups = deepFreeze({
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", tabs: [shellTab("a", loreAria), shellTab("b", loreBran)], activeTabId: "a" },
    { id: "side", tabs: [shellTab("c", writing)], activeTabId: "c" },
  ],
  activeGroupId: "main",
  closed: [],
});
// Duplicate the menu target rather than the active tab. A restored tree or
// collection can mutate nested view state, so the copy owns those objects too.
{
  const location = { ...loreAria, moduleState: { expansions: ["root"] } };
  const history = { back: [home, loreBran], forward: [plugin] };
  const original = shellTab("source", location, { title: "Aria", icon: loreIcon, history });
  const before = deepFreeze(stripOf([original, shellTab("next", home), shellTab("active", loreAria)], "active"));
  const after = check(duplicateTab(before, "source", "copy", 90));
  const copy = activeTab(after);
  assert.deepEqual(tabIds(after), ["source", "copy", "next", "active"]);
  assert.deepEqual(copy, { ...original, id: "copy", lastActiveAt: 90 });
  assert.deepEqual(parseTabsState(serializeTabsState(after)), after);
  assert.notEqual(copy.history.forward, history.forward);
  assert.notEqual(copy.history.back, history.back);
  copy.location.moduleState.expansions.push("child");
  copy.history.back[1].collection.expandedGroups.push("changed");
  copy.history.forward[0].surfaceScrollTop = 99;
  assert.deepEqual(original.location.moduleState.expansions, ["root"]);
  assert.deepEqual(history.back[1].collection.expandedGroups, []);
  assert.equal(history.forward[0].surfaceScrollTop, 0);
  assert.equal(duplicateTab(before, "missing", "new", 91), before);
  assert.equal(duplicateTab(before, "source", "active", 91), before);
}
{
  const pinned = deepFreeze(
    stripOf(
      [
        shellTab("first", home, { pinned: true }),
        shellTab("second", writing, { pinned: true }),
        shellTab("other", home),
      ],
      "first",
    ),
  );
  const after = check(duplicateTab(pinned, "first", "copy", 100));
  assert.deepEqual(tabIds(after), ["first", "second", "copy", "other"]);
  assert.equal(activeTab(after).pinned, false);
  assert.equal(findTab(after, "first").tab.pinned, true);

  const side = check(duplicateTab(twoGroups, "c", "new", 110));
  assert.equal(side.activeGroupId, "side");
  assert.deepEqual(tabIds(side), ["c", "new"]);
  assert.equal(side.groups[0], twoGroups.groups[0]);
  const conflict = check(updateTab(twoGroups, "b", { location: { ...plugin, entityId: loreAria.entityId } }));
  const focused = focusGroup(conflict, "side");
  const copyOwner = check(duplicateTab(focused, "b", "copy", 120));
  assert.equal(activeTab(copyOwner).id, "copy", "another tab in the same group may show the entry");
  const peer = check(updateTab(twoGroups, "c", { location: { ...plugin, entityId: loreBran.entityId } }));
  const redirected = check(duplicateTab(peer, "b", "copy", 130));
  assert.equal(activeTab(redirected).id, "c", "the live entry in the peer wins across views");
  assert.equal(findTab(redirected, "copy"), null);
  assert.equal(redirected.closed, peer.closed);

  for (const location of [settingsGeneral, project]) {
    const singleton = stripOf([shellTab("only", location)], "only");
    assert.equal(duplicateTab(singleton, "only", "copy", 140), singleton);
  }
  const full = stripOf(
    Array.from({ length: TAB_GROUP_LIMIT }, (_, i) => shellTab(String(i), home)),
    "0",
  );
  assert.equal(duplicateTab(full, "0", "extra", 150), full);
  const capped = deepFreeze({ ...full, closed: [shellTab("old", loreBran)] });
  assert.equal(openTab(capped, tabFor("extra", writing), 151), capped);
  assert.equal(openTab(capped, tabFor("extra", writing), 151, { activate: false }), capped);
  assert.equal(canReopenClosedTab(capped, activeGroup(capped)), false);
  assert.equal(reopenClosedTab(capped, 152), capped, "a full group keeps the closed stack intact");
  assert.deepEqual(parseTabsState(serializeTabsState(capped)), capped);
  const sameGroup = { ...full, closed: [shellTab("old", home)] };
  assert.equal(canReopenClosedTab(sameGroup, activeGroup(sameGroup)), true);
  const reused = check(reopenClosedTab(sameGroup, 153));
  assert.equal(activeGroup(reused).tabs.length, TAB_GROUP_LIMIT);
  assert.deepEqual(reused.closed, []);
  const split = check(openTabToSide(capped, tabFor("new", loreBran), 153));
  assert.equal(split.groups[0].tabs.length, TAB_GROUP_LIMIT);
  assert.equal(activeTab(split).id, "new");
  assert.equal(openTabToSide(split, tabFor("extra", home), 154), split);
  const left = focusGroup(split, "main");
  assert.equal(canReopenClosedTab(left, activeGroup(left)), true);
  assert.equal(activeTab(reopenClosedTab(left, 155)).id, "new", "focus-only reopen needs no slot");
  assert.equal(activeTab(openTab(left, tabFor("copy", loreBran), 156)).id, "new");
  assert.deepEqual(parseTabsState(serializeTabsState(split)), split);
}

{
  const archived = loreAria.entityId;
  const pinned = shellTab("pinned", { ...plugin, entityId: archived }, { pinned: true });
  const current = shellTab("active", loreAria, { history: { back: [home], forward: [] } });
  const before = deepFreeze(
    stripOf([pinned, current, shellTab("copy", loreAria), shellTab("next", writing)], "active"),
  );
  const after = check(closeTabsForEntity(before, archived, 200, replacement));
  assert.deepEqual(tabIds(after), ["next"]);
  assert.deepEqual(
    after.closed.map((tab) => tab.id),
    ["pinned", "copy", "active"],
  );
  assert.deepEqual(after.closed.at(-1), current);
  assert.equal(closeTabsForEntity(after, archived, 201, replacement), after);
  const last = check(closeTabsForEntity(stripOf([pinned, current], "active"), archived, 202, replacement));
  assert.equal(activeTab(last).id, replacement.id);
  assert.deepEqual(last.closed, [pinned, current]);
  const across = openTabToSide(before, tabFor("other", loreBran), 203);
  const withCopy = openTab(across, tabFor("right-copy", loreAria), 204, { activate: false });
  const both = check(closeTabsForEntity(withCopy, archived, 205, replacement));
  assert.deepEqual(
    both.groups.map((group) => group.tabs.map((tab) => tab.id)),
    [["next"], ["other"]],
  );
  assert.equal(activeTab(both).id, "other");
  assert.deepEqual(parseTabsState(serializeTabsState(both)), both);
}

const sideRemoved = check(closeTab(twoGroups, "c", 1000, replacement));
assert.deepEqual(
  sideRemoved.groups.map((group) => group.id),
  ["main"],
  "an emptied inactive group is removed",
);
assert.equal(sideRemoved.activeGroupId, "main");
const mainTabClosed = check(closeTab(twoGroups, "a", 1000, replacement));
assert.equal(mainTabClosed.groups.length, 2, "closing a tab that leaves its group non-empty keeps the group");
assert.equal(activeTab(mainTabClosed).id, "b");
const activeGroupEmptied = check(
  closeTab(
    deepFreeze({
      version: TABS_STATE_VERSION,
      splitRatio: 0.5,
      groups: [
        { id: "main", tabs: [shellTab("a", loreAria)], activeTabId: "a" },
        { id: "side", tabs: [shellTab("c", writing), shellTab("d", loreGraph)], activeTabId: "c" },
      ],
      activeGroupId: "main",
      closed: [],
    }),
    "a",
    1000,
    replacement,
  ),
);
assert.deepEqual(
  activeGroupEmptied.groups.map((group) => group.id),
  ["side"],
);
assert.equal(activeGroupEmptied.activeGroupId, "side", "emptying the active group activates the first remaining group");
assert.equal(activeTab(activeGroupEmptied).id, "c");
assert.equal(activeTab(activeGroupEmptied).lastActiveAt, 1000);

// closeOtherTabs and closeTabsToRight

const pinnedStrip = stripOf(
  [
    shellTab("p1", home, { pinned: true }),
    shellTab("p2", loreAt("pinned-two"), { pinned: true }),
    shellTab("a", loreAria),
    shellTab("b", loreBran),
    shellTab("c", writing),
    shellTab("d", loreGraph),
  ],
  "c",
);
const others = check(closeOtherTabs(deepFreeze(pinnedStrip), "b", 9000));
assert.deepEqual(tabIds(others), ["p1", "p2", "b"], "close others keeps pinned tabs and the chosen tab");
assert.equal(activeTab(others).id, "b");
assert.equal(activeTab(others).lastActiveAt, 9000);
assert.deepEqual(
  others.closed.map((tab) => tab.id),
  ["a", "c", "d"],
  "close others pushes closed tabs left to right",
);

const toRight = check(closeTabsToRight(deepFreeze(pinnedStrip), "b", 9000));
assert.deepEqual(tabIds(toRight), ["p1", "p2", "a", "b"], "close to the right keeps tabs on the left and pinned tabs");
assert.equal(activeTab(toRight).id, "b", "closing the active tab to the right activates the chosen tab");
assert.deepEqual(
  toRight.closed.map((tab) => tab.id),
  ["c", "d"],
  "close to the right pushes closed tabs left to right",
);

const toRightInactive = check(closeTabsToRight(deepFreeze(stripOf(pinnedStrip.groups[0].tabs, "a")), "b", 9000));
assert.equal(activeTab(toRightInactive).id, "a", "closing to the right keeps an active tab on the left");
assert.deepEqual(
  toRightInactive.closed.map((tab) => tab.id),
  ["c", "d"],
);
assert.equal(
  closeTabsToRight(deepFreeze(pinnedStrip), "d", 9000),
  pinnedStrip,
  "nothing to the right is the same state",
);

// closeAllTabs

const everyTab = stripOf(
  [shellTab("a", loreAria), shellTab("b", loreBran), shellTab("c", writing), shellTab("d", loreGraph)],
  "b",
);
const allClosed = check(closeAllTabs(deepFreeze(everyTab), "c", 9500, replacement));
assert.deepEqual(tabIds(allClosed), ["replacement"], "close all with no pinned tab leaves only the replacement");
assert.equal(activeTab(allClosed).id, "replacement");
assert.equal(activeTab(allClosed).lastActiveAt, 9500, "the replacement is stamped as active");
assert.equal(allClosed.activeGroupId, "main", "the group keeps its id");
assert.deepEqual(
  allClosed.closed.map((tab) => tab.id),
  ["a", "b", "c", "d"],
  "close all pushes closed tabs left to right",
);

const allUnpinnedActive = check(closeAllTabs(deepFreeze(pinnedStrip), "a", 9500, replacement));
assert.deepEqual(tabIds(allUnpinnedActive), ["p1", "p2"], "close all keeps pinned tabs");
assert.equal(activeTab(allUnpinnedActive).id, "p1", "an unpinned active tab hands over to the first pinned tab");
assert.equal(activeTab(allUnpinnedActive).lastActiveAt, 9500, "the first pinned tab is stamped when it becomes active");
assert.deepEqual(
  allUnpinnedActive.closed.map((tab) => tab.id),
  ["a", "b", "c", "d"],
  "close all keeps the unpinned tabs in the closed stack, left to right",
);

const closeAllKeepsPinned = check(
  closeAllTabs(deepFreeze(stripOf(pinnedStrip.groups[0].tabs, "p2")), "a", 9500, replacement),
);
assert.deepEqual(
  tabIds(closeAllKeepsPinned),
  ["p1", "p2"],
  "close all keeps pinned tabs when the active tab is pinned",
);
assert.equal(activeTab(closeAllKeepsPinned).id, "p2", "a pinned active tab stays active");
assert.equal(activeTab(closeAllKeepsPinned).lastActiveAt, 0, "a pinned active tab that stays active is not restamped");

const reopenOrder = check(
  stripOf(
    [
      shellTab("keep", home, { pinned: true }),
      ...Array.from({ length: 12 }, (_, index) => shellTab(`t${index}`, loreAt(String(index)))),
    ],
    "t5",
  ),
);
const cappedAll = check(closeAllTabs(deepFreeze(reopenOrder), "t5", 9600, replacement));
assert.deepEqual(tabIds(cappedAll), ["keep"], "close all keeps the pinned tab");
assert.deepEqual(
  cappedAll.closed.map((tab) => tab.id),
  Array.from({ length: 10 }, (_, index) => `t${index + 2}`),
  "the closed stack keeps the newest ten tabs, left to right",
);
const reopenedFirst = check(reopenClosedTab(deepFreeze(cappedAll), 9700));
assert.equal(activeTab(reopenedFirst).id, "t11", "reopening after close all brings back the rightmost tab first");

const allPinned = deepFreeze(
  stripOf([shellTab("p1", home, { pinned: true }), shellTab("p2", loreAt("pinned-two"), { pinned: true })], "p1"),
);
assert.equal(closeAllTabs(allPinned, "p1", 9500, replacement), allPinned, "all pinned tabs give the same state");
const knownOnly = deepFreeze(stripOf([shellTab("a", loreAria)], "a"));
assert.equal(
  closeAllTabs(knownOnly, "missing", 1, replacement),
  knownOnly,
  "closeAllTabs with an unknown id is a no-op",
);

const sideOfGroups = deepFreeze({
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", tabs: [shellTab("a", loreAria), shellTab("b", loreBran)], activeTabId: "a" },
    { id: "side", tabs: [shellTab("c", writing)], activeTabId: "c" },
  ],
  activeGroupId: "main",
  closed: [],
});
const emptiedActive = check(closeAllTabs(sideOfGroups, "a", 1000, replacement));
assert.deepEqual(
  emptiedActive.groups.map((group) => group.id),
  ["side"],
  "close all removes an emptied group",
);
assert.equal(emptiedActive.activeGroupId, "side", "emptying the active group activates the first remaining group");
assert.equal(activeTab(emptiedActive).id, "c");
assert.equal(activeTab(emptiedActive).lastActiveAt, 1000);
assert.deepEqual(
  emptiedActive.closed.map((tab) => tab.id),
  ["a", "b"],
);

const sideActive = deepFreeze({ ...sideOfGroups, activeGroupId: "side" });
const emptiedInactive = check(closeAllTabs(sideActive, "a", 1000, replacement));
assert.deepEqual(
  emptiedInactive.groups.map((group) => group.id),
  ["side"],
  "an emptied inactive group is removed",
);
assert.equal(emptiedInactive.activeGroupId, "side", "emptying an inactive group keeps the active group");
assert.equal(activeTab(emptiedInactive).id, "c");

// reopenClosedTab

const history = recordShellLocation(emptyShellNavigationHistory(), home);
const withPinned = check(
  stripOf(
    [
      shellTab("p", loreAria, { pinned: true, history, lastActiveAt: 100 }),
      shellTab("a", loreBran),
      shellTab("b", writing),
    ],
    "a",
  ),
);
const pinnedClosed = check(closeTab(deepFreeze(withPinned), "p", 1000, replacement));
const reopened = check(reopenClosedTab(deepFreeze(pinnedClosed), 2000));
assert.deepEqual(tabIds(reopened), ["p", "a", "b"], "a reopened pinned tab returns to the pinned region");
assert.equal(activeTab(reopened).id, "p", "a reopened tab is activated");
assert.equal(findTab(reopened, "p").tab.pinned, true, "reopening keeps the pinned flag");
assert.deepEqual(findTab(reopened, "p").tab.history, history, "reopening keeps the tab's history");
assert.deepEqual(reopened.closed, [], "reopening removes the entry from the stack");

const aria = stripOf([shellTab("home", home), shellTab("aria", loreAria)], "aria");
const ariaClosed = check(closeTab(deepFreeze(aria), "aria", 1000, replacement));
const ariaAgain = check(openTab(deepFreeze(ariaClosed), tabFor("aria-2", loreAria), 1500));
const ariaReopened = check(reopenClosedTab(deepFreeze(ariaAgain), 2000));
assert.deepEqual(tabIds(ariaReopened), ["home", "aria-2"], "reopening an open identity does not duplicate it");
assert.equal(activeTab(ariaReopened).id, "aria-2", "reopening an open identity activates that tab");
assert.deepEqual(ariaReopened.closed, [], "the reopened entry is dropped");

const settingsOpen = check(
  stripOf([shellTab("s1", settingsGeneral), shellTab("h", home)], "h", [shellTab("s0", settingsAdvanced)]),
);
const settingsReopened = check(reopenClosedTab(deepFreeze(settingsOpen), 3000));
assert.equal(
  activeTab(settingsReopened).id,
  "s1",
  "settings sections share one identity, so the open tab is activated",
);
assert.equal(settingsReopened.groups[0].tabs.length, 2);

const clashing = check(stripOf([shellTab("dup", home)], "dup", [shellTab("dup", plugin)]));
const clashReopened = check(reopenClosedTab(deepFreeze(clashing), 3000));
assert.deepEqual(tabIds(clashReopened), ["dup"], "a closed entry whose id is open is dropped");
assert.equal(activeTab(clashReopened).location.kind, "home", "the open tab is not replaced");
assert.deepEqual(clashReopened.closed, []);

const emptyStack = createTabsState(tabFor("home", home), "main", 1000);
assert.equal(reopenClosedTab(emptyStack, 2000), emptyStack, "an empty closed stack returns the same state");

// setTabPinned and moveTab

const regions = check(
  stripOf(
    [
      shellTab("p1", home, { pinned: true }),
      shellTab("p2", loreAt("pinned-two"), { pinned: true }),
      shellTab("a", loreAria),
      shellTab("b", loreBran),
      shellTab("c", writing),
    ],
    "a",
  ),
);
const pinB = check(setTabPinned(deepFreeze(regions), "b", true));
assert.deepEqual(tabIds(pinB), ["p1", "p2", "b", "a", "c"], "pinning goes to the end of the pinned region");
const unpinP1 = check(setTabPinned(deepFreeze(regions), "p1", false));
assert.deepEqual(tabIds(unpinP1), ["p2", "p1", "a", "b", "c"], "unpinning goes to the start of the unpinned region");
assert.equal(
  setTabPinned(deepFreeze(regions), "p1", true),
  regions,
  "pinning an already pinned tab returns the same state",
);
assert.equal(setTabPinned(regions, "missing", true), regions, "an unknown tab id returns the same state");

assert.equal(moveTab(deepFreeze(regions), "a", 0), regions, "an unpinned tab cannot move into the pinned region");
assert.deepEqual(
  tabIds(moveTab(deepFreeze(regions), "a", 99)),
  ["p1", "p2", "b", "c", "a"],
  "a move past the end clamps to the last tab",
);
assert.equal(moveTab(deepFreeze(regions), "p2", 4), regions, "a pinned tab cannot move out of the pinned region");
assert.deepEqual(
  tabIds(moveTab(deepFreeze(regions), "p1", 3)),
  ["p2", "p1", "a", "b", "c"],
  "a pinned tab stays in the pinned region",
);
assert.deepEqual(
  tabIds(moveTab(deepFreeze(regions), "c", 0)),
  ["p1", "p2", "c", "a", "b"],
  "an unpinned tab moves to the start of the unpinned region",
);
assert.deepEqual(
  tabIds(moveTab(deepFreeze(regions), "c", 3)),
  ["p1", "p2", "a", "c", "b"],
  "a move inside the unpinned region is applied",
);
assert.equal(moveTab(deepFreeze(regions), "b", 3), regions, "a move to the same index returns the same state");
assert.equal(moveTab(regions, "b", Number.NaN), regions, "a non-finite index returns the same state");

// activateRelativeTab and activateTabAt

const cycle = check(stripOf([shellTab("a", loreAria), shellTab("b", loreBran), shellTab("c", writing)], "a"));
assert.equal(
  activeTab(deepFreeze(activateRelativeTab(cycle, -1, 3000))).id,
  "c",
  "ctrl-shift-tab wraps to the last tab",
);
assert.equal(
  activeTab(activateRelativeTab(activateRelativeTab(cycle, -1, 3000), 1, 3100)).id,
  "a",
  "ctrl-tab wraps to the first tab",
);
assert.equal(activeTab(activateRelativeTab(cycle, 1, 3000)).id, "b");
assert.equal(activeTab(activateRelativeTab(cycle, -4, 3000)).id, "c", "a large negative step wraps");
assert.equal(findTab(activateRelativeTab(cycle, 1, 3000), "b").tab.lastActiveAt, 3000);

const middle = check(stripOf([shellTab("a", loreAria), shellTab("b", loreBran), shellTab("c", writing)], "b"));
assert.equal(activeTab(activateTabAt(deepFreeze(middle), 0, 4000)).id, "a", "index 0 is the first tab");
assert.equal(activeTab(activateTabAt(deepFreeze(middle), -1, 4000)).id, "c", "index -1 is the last tab");
assert.equal(activateTabAt(deepFreeze(middle), 3, 4000), middle, "an index past the end returns the same state");
assert.equal(
  activateTabAt(deepFreeze(middle), -2, 4000),
  middle,
  "a negative index other than -1 returns the same state",
);
assert.equal(activateTabAt(deepFreeze(middle), 1.5, 4000), middle, "a fractional index returns the same state");

// identity and lookups

assert.equal(tabIdentity(loreAria), "workspace:lore:library:aria-venn");
const scrolled = {
  ...loreAria,
  surfaceScrollTop: 320,
  panes: { ...panes, contentWidth: 500 },
  collection: { ...collection, scrollTop: 77, query: { ...collection.query, textSearch: "harbor" } },
};
assert.equal(tabIdentity(scrolled), tabIdentity(loreAria), "scroll, collection and pane changes keep the identity");
assert.notEqual(
  tabIdentity(loreAt("aria-venn", "graph")),
  tabIdentity(loreAria),
  "a different view is a different identity",
);
assert.notEqual(tabIdentity(loreBran), tabIdentity(loreAria), "a different entity is a different identity");
assert.equal(tabIdentity(settingsGeneral), tabIdentity(settingsAdvanced), "settings sections share an identity");
assert.notEqual(tabIdentity(settingsGeneral), tabIdentity(project), "settings and project are distinct");
assert.equal(tabIdentity(home), "home");
assert.equal(tabIdentity(plugin), "plugin:daena.example:main:");
assert.equal(tabIdentity({ ...plugin, entityId: "x" }), "plugin:daena.example:main:x");

const duplicates = stripOf(
  [
    shellTab("early", loreAria, { lastActiveAt: 100 }),
    shellTab("late", scrolled, { lastActiveAt: 300 }),
    shellTab("other", loreBran, { lastActiveAt: 900 }),
  ],
  "other",
);
assert.equal(
  findTabByIdentity(duplicates, tabIdentity(loreAria)).id,
  "late",
  "the most recently active matching tab wins",
);
assert.equal(findTabByIdentity(duplicates, "workspace:lore:library:none"), null);
const acrossGroups = deepFreeze({
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", tabs: [shellTab("early", loreAria, { lastActiveAt: 100 })], activeTabId: "early" },
    { id: "side", tabs: [shellTab("late", loreAria, { lastActiveAt: 300 })], activeTabId: "late" },
  ],
  activeGroupId: "main",
  closed: [],
});
assert.equal(findTabByIdentity(acrossGroups, tabIdentity(loreAria)).id, "late", "identity lookup searches every group");
const tied = stripOf(
  [shellTab("first", loreAria, { lastActiveAt: 50 }), shellTab("second", scrolled, { lastActiveAt: 50 })],
  "first",
);
assert.equal(findTabByIdentity(tied, tabIdentity(loreAria)).id, "first", "a tie keeps the earlier tab");

const sectioned = stripOf(
  [
    shellTab("home", home, { lastActiveAt: 500 }),
    shellTab("aria", loreAria, { lastActiveAt: 100 }),
    shellTab("bran", loreBran, { lastActiveAt: 300 }),
    shellTab("writing", writing, { lastActiveAt: 900 }),
    shellTab("plugin", plugin, { lastActiveAt: 700 }),
    shellTab("settings", { kind: "settings", section: "lore" }, { lastActiveAt: 999 }),
    shellTab("project", { kind: "project", section: "lore" }, { lastActiveAt: 1000 }),
  ],
  "home",
);
assert.equal(
  mostRecentTabForSection(sectioned, "lore").id,
  "plugin",
  "the most recent workspace or plugin tab of the section wins",
);
assert.equal(mostRecentTabForSection(sectioned, "writing").id, "writing");
assert.equal(mostRecentTabForSection(sectioned, "maps"), null, "no tab in the section gives null");
assert.equal(
  mostRecentTabForSection(
    stripOf([shellTab("set", { kind: "settings", section: "houses" }, { lastActiveAt: 5 }), shellTab("h", home)], "h"),
    "houses",
  ),
  null,
  "settings tabs are ignored by the section rule",
);
assert.equal(
  mostRecentTabForSection(
    stripOf([shellTab("x", loreAria, { lastActiveAt: 50 }), shellTab("y", loreBran, { lastActiveAt: 50 })], "x"),
    "lore",
  ).id,
  "x",
  "a tie keeps the earlier tab",
);

// updateTab

const renamed = check(
  updateTab(deepFreeze(stripOf([shellTab("a", loreAria, { lastActiveAt: 42 })], "a")), "a", {
    id: "zzz",
    pinned: true,
    title: "Aria Venn",
    location: loreBran,
    icon: loreIcon,
  }),
);
const renamedTab = findTab(renamed, "a").tab;
assert.equal(renamedTab.id, "a", "updateTab cannot change the id");
assert.equal(renamedTab.pinned, false, "updateTab cannot change pinned");
assert.equal(renamedTab.title, "Aria Venn");
assert.deepEqual(renamedTab.location, loreBran);
assert.deepEqual(renamedTab.icon, loreIcon);
assert.equal(renamedTab.lastActiveAt, 42, "updateTab cannot change lastActiveAt");
const untouched = deepFreeze(stripOf([shellTab("a", loreAria)], "a"));
assert.equal(updateTab(untouched, "missing", { title: "x" }), untouched, "updateTab with an unknown id is a no-op");
assert.equal(closeTab(untouched, "missing", 1, replacement), untouched, "closeTab with an unknown id is a no-op");
assert.equal(closeOtherTabs(untouched, "missing", 1), untouched, "closeOtherTabs with an unknown id is a no-op");
assert.equal(closeTabsToRight(untouched, "missing", 1), untouched, "closeTabsToRight with an unknown id is a no-op");

// each tab keeps its own history

const historyA = { back: [home], forward: [] };
const historyB = { back: [loreAria], forward: [writing] };
let histories = check(stripOf([shellTab("a", loreAria), shellTab("b", loreBran)], "a"));
histories = check(updateTab(deepFreeze(histories), "a", { history: historyA }));
histories = check(updateTab(deepFreeze(histories), "b", { history: historyB }));
histories = check(activateTab(deepFreeze(histories), "b", 100));
histories = check(activateTab(deepFreeze(histories), "a", 200));
histories = check(activateTab(deepFreeze(histories), "b", 300));
assert.deepEqual(findTab(histories, "a").tab.history, historyA, "tab a keeps its history across switches");
assert.deepEqual(findTab(histories, "b").tab.history, historyB, "tab b keeps its history across switches");
assert.notEqual(
  findTab(histories, "a").tab.history.back,
  findTab(histories, "b").tab.history.back,
  "histories are not shared",
);

const sharedHistory = { back: [home], forward: [] };
const sharedStart = check(stripOf([shellTab("base", home)], "base"));
const sharedOpened = check(openTab(deepFreeze(sharedStart), tabFor("x", loreAria, { history: sharedHistory }), 1));
const sharedBoth = check(
  openTab(deepFreeze(sharedOpened), tabFor("y", loreBran, { history: sharedHistory }), 2, { activate: false }),
);
assert.notEqual(
  findTab(sharedBoth, "x").tab.history.back,
  findTab(sharedBoth, "y").tab.history.back,
  "tabs opened with the same history object do not share arrays",
);

// persistence

assert.equal(tabsStorageKey("proj-1"), "daena:tabs:proj-1");

const full = check(
  stripOf(
    [
      shellTab("p", loreAria, {
        pinned: true,
        title: "Aria",
        icon: loreIcon,
        lastActiveAt: 10,
        history: { back: [home], forward: [loreGraph] },
      }),
      shellTab("w", writing, { lastActiveAt: 20, icon: { kind: "entity", section: "lore", entityType: "person" } }),
      shellTab("pl", plugin, { icon: { kind: "plugin", key: "daena.example:main" } }),
      shellTab("set", settingsGeneral, { icon: { kind: "settings" } }),
    ],
    "w",
    [shellTab("old", project, { icon: { kind: "project" } })],
  ),
);
const raw = serializeTabsState(full);
assert.deepEqual(parseTabsState(raw), full, "a serialized state parses back to an equal state");
assert.deepEqual(parseTabsState(JSON.parse(raw)), full, "an already parsed value is accepted");

assert.equal(parseTabsState("{not json"), null, "invalid JSON gives null");
assert.equal(parseTabsState({ ...full, version: 3 }), null, "a wrong version gives null");
assert.equal(parseTabsState(JSON.stringify({ ...full, version: 3 })), null, "a wrong version in JSON gives null");
assert.equal(parseTabsState(null), null);
assert.equal(parseTabsState("[]"), null);
assert.equal(parseTabsState(42), null);
assert.equal(parseTabsState({ ...full, groups: "nope" }), null, "groups that are not an array give null");

const goodAndBad = {
  version: 1,
  groups: [
    {
      id: "main",
      activeTabId: "a",
      tabs: [
        shellTab("a", loreAria),
        { id: "bad", location: { kind: "workspace", section: "lore" } },
        shellTab("b", loreBran),
      ],
    },
  ],
  activeGroupId: "main",
  closed: [],
};
const keptGood = check(parseTabsState(goodAndBad));
assert.deepEqual(
  keptGood.groups[0].tabs.map((tab) => tab.id),
  ["a", "b"],
  "one bad tab does not drop the good ones",
);

const duplicateTabs = {
  version: 1,
  groups: [
    {
      id: "main",
      activeTabId: "a",
      tabs: [
        shellTab("a", loreAria, { title: "first" }),
        shellTab("a", loreBran, { title: "second" }),
        shellTab("c", home),
      ],
    },
  ],
  activeGroupId: "main",
  closed: [],
};
const dedupedTabs = check(parseTabsState(duplicateTabs));
assert.deepEqual(
  dedupedTabs.groups[0].tabs.map((tab) => tab.id),
  ["a", "c"],
  "a duplicate tab id is dropped",
);
assert.equal(dedupedTabs.groups[0].tabs[0].title, "first", "the first occurrence wins");

const duplicateAcrossGroups = {
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", activeTabId: "a", tabs: [shellTab("a", loreAria)] },
    { id: "side", activeTabId: "a", tabs: [shellTab("a", loreBran), shellTab("c", writing)] },
    { id: "main", activeTabId: "z", tabs: [shellTab("z", home)] },
  ],
  activeGroupId: "side",
  closed: [],
};
const dedupedGroups = check(parseTabsState(duplicateAcrossGroups));
assert.deepEqual(
  dedupedGroups.groups.map((group) => group.id),
  ["main", "side"],
  "a duplicate group id is dropped",
);
assert.deepEqual(
  dedupedGroups.groups[1].tabs.map((tab) => tab.id),
  ["c"],
  "a tab id seen in an earlier group is dropped",
);
assert.equal(dedupedGroups.groups[1].activeTabId, "c", "an active tab that was dropped falls back to the first tab");

const badActive = {
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", activeTabId: "missing", tabs: [shellTab("a", loreAria), shellTab("b", loreBran)] },
    { id: "side", activeTabId: "c", tabs: [shellTab("c", writing)] },
  ],
  activeGroupId: "nope",
  closed: [],
};
const fixedActive = check(parseTabsState(badActive));
assert.equal(fixedActive.groups[0].activeTabId, "a", "an invalid activeTabId falls back to the first tab");
assert.equal(fixedActive.activeGroupId, "main", "an invalid activeGroupId falls back to the first group");

const unordered = {
  version: 1,
  groups: [
    { id: "main", activeTabId: "u", tabs: [shellTab("u", loreAria), shellTab("p", loreBran, { pinned: true })] },
  ],
  activeGroupId: "main",
  closed: [],
};
const partitioned = check(parseTabsState(unordered));
assert.deepEqual(
  partitioned.groups[0].tabs.map((tab) => tab.id),
  ["p", "u"],
  "pinned tabs move to the start",
);
assert.equal(partitioned.groups[0].activeTabId, "u", "a valid active tab is kept after partitioning");

const invalidHistory = {
  version: 1,
  groups: [
    {
      id: "main",
      activeTabId: "a",
      tabs: [
        {
          id: "a",
          location: loreAria,
          title: "a",
          icon: { kind: "home" },
          pinned: false,
          lastActiveAt: 0,
          history: {
            back: [
              null,
              ...Array.from({ length: 20 }, (_, index) => loreAt(String(index))),
              "nope",
              ...Array.from({ length: 25 }, (_, index) => loreAt(String(index + 20))),
            ],
            forward: [...Array.from({ length: 45 }, (_, index) => loreAt(String(index))), null],
          },
        },
      ],
    },
  ],
  activeGroupId: "main",
  closed: [],
};
const cappedHistory = check(parseTabsState(invalidHistory));
const cappedTab = cappedHistory.groups[0].tabs[0];
assert.equal(cappedTab.history.back.length, 40, "back keeps the last forty valid entries");
assert.equal(cappedTab.history.back[0].entityId, "5", "back drops the oldest entries first");
assert.equal(cappedTab.history.back.at(-1).entityId, "44");
assert.equal(cappedTab.history.forward.length, 40, "forward keeps the first forty valid entries");
assert.equal(cappedTab.history.forward[0].entityId, "0");
assert.equal(cappedTab.history.forward.at(-1).entityId, "39");

const badIcon = {
  version: 1,
  groups: [{ id: "main", activeTabId: "a", tabs: [{ ...shellTab("a", loreAria), icon: { kind: "bogus" } }] }],
  activeGroupId: "main",
  closed: [],
};
assert.deepEqual(
  check(parseTabsState(badIcon)).groups[0].tabs[0].icon,
  { kind: "home" },
  "an invalid icon falls back to home",
);

// discardTab

const discardStrip = deepFreeze(
  stripOf(
    [
      shellTab("a", loreAria, { lastActiveAt: 1 }),
      shellTab("b", loreBran, { lastActiveAt: 2 }),
      shellTab("c", writing, { lastActiveAt: 3 }),
    ],
    "b",
    [shellTab("old", home)],
  ),
);
assert.equal(discardTab(discardStrip, "missing"), discardStrip, "discarding an unknown id returns the same state");
const onlyDiscard = deepFreeze(stripOf([shellTab("a", loreAria)], "a", [shellTab("old", home)]));
assert.equal(discardTab(onlyDiscard, "a"), onlyDiscard, "discarding the last tab returns the same state");

const discardedMiddle = check(discardTab(discardStrip, "b"));
assert.deepEqual(tabIds(discardedMiddle), ["a", "c"]);
assert.equal(activeTab(discardedMiddle).id, "c", "discarding the active middle tab activates its right neighbour");
assert.equal(findTab(discardedMiddle, "c").tab.lastActiveAt, 3, "discard does not stamp a new activation time");
assert.equal(discardedMiddle.closed, discardStrip.closed, "discard does not touch the closed stack");

const discardedLast = check(discardTab(deepFreeze(stripOf(discardStrip.groups[0].tabs, "c")), "c"));
assert.equal(activeTab(discardedLast).id, "b", "discarding the active last tab activates its left neighbour");
assert.deepEqual(discardedLast.closed, []);

const discardedInactive = check(discardTab(discardStrip, "a"));
assert.equal(activeTab(discardedInactive).id, "b", "discarding an inactive tab keeps the active tab");
assert.deepEqual(tabIds(discardedInactive), ["b", "c"]);
assert.equal(discardedInactive.closed, discardStrip.closed);

const discardGroups = deepFreeze({
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", tabs: [shellTab("a", loreAria, { lastActiveAt: 4 })], activeTabId: "a" },
    {
      id: "side",
      tabs: [shellTab("c", writing, { lastActiveAt: 8 }), shellTab("d", loreGraph, { lastActiveAt: 9 })],
      activeTabId: "c",
    },
  ],
  activeGroupId: "main",
  closed: [shellTab("old", home)],
});
const discardedSide = check(discardTab(discardGroups, "c"));
assert.equal(discardedSide.groups.length, 2, "discarding a tab that leaves its group non-empty keeps the group");
assert.equal(discardedSide.groups[1].activeTabId, "d", "an inactive group's active tab hands over to its neighbour");
assert.equal(discardedSide.activeGroupId, "main");
assert.equal(discardedSide.closed, discardGroups.closed);

const discardedActiveGroup = check(discardTab(discardGroups, "a"));
assert.deepEqual(
  discardedActiveGroup.groups.map((group) => group.id),
  ["side"],
  "discarding the only tab of the active group removes that group",
);
assert.equal(discardedActiveGroup.activeGroupId, "side");
assert.equal(activeTab(discardedActiveGroup).id, "c");
assert.equal(activeTab(discardedActiveGroup).lastActiveAt, 8, "discard does not stamp the group it activates");
assert.equal(discardedActiveGroup.closed, discardGroups.closed);

const discardedInactiveGroup = check(
  discardTab(
    deepFreeze({
      version: TABS_STATE_VERSION,
      splitRatio: 0.5,
      groups: [
        { id: "main", tabs: [shellTab("a", loreAria), shellTab("b", loreBran)], activeTabId: "a" },
        { id: "side", tabs: [shellTab("c", writing)], activeTabId: "c" },
      ],
      activeGroupId: "main",
      closed: [],
    }),
    "c",
  ),
);
assert.deepEqual(
  discardedInactiveGroup.groups.map((group) => group.id),
  ["main"],
  "discarding the only tab of an inactive group removes that group",
);
assert.equal(activeTab(discardedInactiveGroup).id, "a");

// pruneTabs

const pruneBase = deepFreeze(
  stripOf(
    [
      shellTab("a", loreAria, { lastActiveAt: 1 }),
      shellTab("b", loreBran, { lastActiveAt: 2 }),
      shellTab("c", writing, { lastActiveAt: 3 }),
    ],
    "b",
    [shellTab("old", plugin), shellTab("keep-closed", home)],
  ),
);
assert.equal(
  pruneTabs(pruneBase, () => true, replacement, 50),
  pruneBase,
  "pruning nothing returns the same state",
);

const prunedMiddle = check(pruneTabs(pruneBase, (tab) => tab.id !== "b" && tab.id !== "old", replacement, 50));
assert.deepEqual(tabIds(prunedMiddle), ["a", "c"]);
assert.equal(activeTab(prunedMiddle).id, "c", "pruning the active tab activates the right kept neighbour");
assert.equal(activeTab(prunedMiddle).lastActiveAt, 50, "pruning the active tab stamps the neighbour");
assert.deepEqual(
  prunedMiddle.closed.map((tab) => tab.id),
  ["keep-closed"],
  "pruned closed entries go away and dropped open tabs are not pushed onto closed",
);

const prunedRight = check(pruneTabs(pruneBase, (tab) => tab.id === "a" || tab.id === "keep-closed", replacement, 60));
assert.equal(activeTab(prunedRight).id, "a", "when the right neighbour is also dropped, the left one activates");
assert.equal(activeTab(prunedRight).lastActiveAt, 60);
assert.deepEqual(
  prunedRight.closed.map((tab) => tab.id),
  ["keep-closed"],
);

const prunedNone = check(pruneTabs(pruneBase, () => false, tabFor("fresh", home), 70));
assert.deepEqual(tabIds(prunedNone), ["fresh"], "pruning every tab leaves the replacement");
assert.equal(activeTab(prunedNone).lastActiveAt, 70);
assert.equal(prunedNone.activeGroupId, "main", "the replacement keeps the active group id");
assert.deepEqual(prunedNone.closed, [], "a full prune also clears rejected closed tabs");

const pruneGroups = deepFreeze({
  version: TABS_STATE_VERSION,
  splitRatio: 0.5,
  groups: [
    { id: "main", tabs: [shellTab("a", loreAria, { lastActiveAt: 1 })], activeTabId: "a" },
    {
      id: "side",
      tabs: [shellTab("c", writing, { lastActiveAt: 2 }), shellTab("d", loreBran, { lastActiveAt: 3 })],
      activeTabId: "c",
    },
  ],
  activeGroupId: "main",
  closed: [shellTab("old", home)],
});
const prunedActiveGroup = check(pruneTabs(pruneGroups, (tab) => tab.id !== "a", replacement, 80));
assert.deepEqual(
  prunedActiveGroup.groups.map((group) => group.id),
  ["side"],
  "an emptied group is removed",
);
assert.equal(prunedActiveGroup.activeGroupId, "side", "emptying the active group activates the first remaining group");
assert.equal(activeTab(prunedActiveGroup).id, "c");
assert.equal(activeTab(prunedActiveGroup).lastActiveAt, 80);
assert.equal(prunedActiveGroup.closed.length, 1, "a kept closed tab stays");

const prunedSideActive = check(pruneTabs(pruneGroups, (tab) => tab.id !== "c", replacement, 90));
assert.equal(prunedSideActive.activeGroupId, "main");
assert.equal(activeTab(prunedSideActive).id, "a");
assert.equal(activeTab(prunedSideActive).lastActiveAt, 1, "keeping the global active tab does not restamp it");
const prunedSide = prunedSideActive.groups.find((group) => group.id === "side");
assert.equal(prunedSide.activeTabId, "d", "a background group activates the neighbour of its dropped active tab");
assert.equal(
  prunedSide.tabs.find((tab) => tab.id === "d").lastActiveAt,
  3,
  "a background group does not get a new activation time",
);

const manyClosed = Array.from({ length: 12 }, (_, index) => shellTab(`old-${index}`, loreAt(String(index))));
const closedFiltered = {
  version: 1,
  groups: [{ id: "main", activeTabId: "a", tabs: [shellTab("a", loreAria)] }],
  activeGroupId: "main",
  closed: [shellTab("a", loreBran), ...manyClosed, null, { id: "" }],
};
const keptClosed = check(parseTabsState(closedFiltered));
assert.deepEqual(
  keptClosed.closed.map((tab) => tab.id),
  Array.from({ length: 10 }, (_, index) => `old-${index + 2}`),
  "closed entries clashing with open ids and invalid entries are dropped, and the last ten are kept",
);
assert.deepEqual(
  check(parseTabsState({ ...full, closed: undefined })).closed,
  [],
  "missing closed gives an empty stack",
);

const bigGroup = {
  version: 1,
  groups: [
    {
      id: "main",
      activeTabId: "t0",
      tabs: Array.from({ length: TAB_GROUP_LIMIT + 5 }, (_, index) => shellTab(`t${index}`, home)),
    },
  ],
  activeGroupId: "main",
  closed: [],
};
assert.equal(
  check(parseTabsState(bigGroup)).groups[0].tabs.length,
  TAB_GROUP_LIMIT,
  "a group keeps at most TAB_GROUP_LIMIT tabs",
);
const overflow = { ...bigGroup, version: 2, splitRatio: 0.5 };
overflow.groups[0].activeTabId = `t${TAB_GROUP_LIMIT + 4}`;
assert.throws(() => assertTabsInvariants(overflow), /limit/);
assert.equal(activeTab(check(parseTabsState(overflow))).id, overflow.groups[0].activeTabId);
assert.deepEqual(
  check(parseTabsState(overflow)).closed.map((tab) => tab.id),
  ["t100", "t101", "t102", "t103", "t99"],
);
for (const version of [1, 2]) {
  const displaced = shellTab("last-pin", loreAria, { pinned: true, history: { back: [writing], forward: [project] } });
  const old = shellTab("old", loreBran);
  const tabs = Array.from({ length: TAB_GROUP_LIMIT - 1 }, (_, i) => shellTab(String(i), home, { pinned: true }));
  const legacy = deepFreeze({
    ...bigGroup,
    version,
    closed: [old, displaced],
    groups: [{ id: "main", tabs: [...tabs, displaced, shellTab("active", writing)], activeTabId: "active" }],
  });
  const restored = check(parseTabsState(legacy));
  assert.equal(activeTab(restored).id, "active");
  assert.deepEqual(restored.closed, [old, displaced], "the displaced pin is recoverable exactly once");
  assert.deepEqual(parseTabsState(serializeTabsState(restored)), restored);
  const reopened = check(reopenClosedTab(discardTab(restored, "1"), 99));
  assert.equal(activeTab(reopened).id, displaced.id);
  assert.equal(activeTab(reopened).pinned, true);
  assert.deepEqual(activeTab(reopened).history, displaced.history);
}

assert.equal(
  parseTabsState({
    version: 1,
    groups: [{ id: "g", tabs: [{ id: "", location: home }] }],
    activeGroupId: "g",
    closed: [],
  }),
  null,
  "a state with no valid tab gives null",
);
assert.equal(
  parseTabsState({ version: 1, groups: [], activeGroupId: "g", closed: [] }),
  null,
  "a state with no groups gives null",
);
assert.equal(
  parseTabsState({ version: 1, groups: [{ id: 7, tabs: [shellTab("a", home)] }], activeGroupId: "7", closed: [] }),
  null,
  "a state whose only group has a non-string id gives null",
);

const messy = deepFreeze({
  version: 1,
  groups: [
    {
      id: "main",
      activeTabId: "nope",
      tabs: [
        { id: "u", location: home, title: "u", icon: { kind: "bogus" } },
        { id: "p", location: loreAria, title: "p", pinned: true, history: { back: [null, loreBran] } },
      ],
    },
  ],
  activeGroupId: "nope",
  closed: [],
});
const messyBefore = JSON.stringify(messy);
const messyParsed = parseTabsState(messy);
assert.notEqual(messyParsed, null, "a messy state still parses");
assert.equal(JSON.stringify(messy), messyBefore, "parsing does not change the input");
check(messyParsed);
assert.deepEqual(
  messyParsed.groups[0].tabs.map((tab) => tab.id),
  ["p", "u"],
);
assert.equal(
  messyParsed.groups[0].activeTabId,
  "p",
  "an invalid active tab falls back to the first tab after partitioning",
);
assert.deepEqual(
  messyParsed.groups[0].tabs[0].history,
  { back: [], forward: [] },
  "a history without a forward array is empty",
);

// Two groups keep tab identity, pinned regions, history and left-to-right order.
{
  const base = deepFreeze(
    stripOf(
      [
        shellTab("p", loreAria, { pinned: true, history, lastActiveAt: 10 }),
        shellTab("q", home, { pinned: true }),
        shellTab("b", loreBran),
        shellTab("w", writing),
      ],
      "p",
      [shellTab("closed", project)],
    ),
  );
  const only = deepFreeze(createTabsState(tabFor("one", home), "main", 1));
  assert.equal(moveTabToGroup(only, "one", "new-right", 2), only);
  assert.equal(moveTabToGroup(base, "p", "main", 2), base);
  assert.equal(moveTabToGroup(base, "p", "missing", 2), base);
  assert.equal(moveTabToGroup(base, "missing", "new-right", 2), base);

  const split = deepFreeze(check(moveTabToGroup(base, "p", "new-right", 15)));
  const right = split.groups[1].id;
  assert.equal(split.activeGroupId, right);
  assert.equal(split.groups[0].activeTabId, "q");
  assert.deepEqual(activeTab(split), { ...base.groups[0].tabs[0], lastActiveAt: 15 });
  assert.equal(split.closed, base.closed);
  assert.equal(moveTabToGroup(split, "b", "new-right", 16), split, "no third group");
  assert.equal(focusGroup(split, "missing", 16), split);
  assert.equal(focusGroup(split, right, 16), split);
  const focused = check(focusGroup(split, "main", 17));
  assert.equal(activeTab(focused).lastActiveAt, 17);
  assert.equal(focused.groups[1], split.groups[1]);
  assert.equal(activeTab(activateRelativeTab(focused, 1, 18)).id, "b");

  const withB = check(moveTabToGroup(focused, "b", right, 19));
  assert.equal(withB.groups[0].activeTabId, "q", "moving an inactive tab keeps the source selection");
  const pinned = check(moveTabToGroup(withB, "q", right, 20));
  assert.deepEqual(tabIds(pinned), ["p", "q", "b"]);
  assert.equal(pinned.groups[0].activeTabId, "w", "the last active tab hands over to its left neighbour");
  const left = check(moveTabToGroup(pinned, "q", "main", 21));
  assert.equal(left.activeGroupId, "main");
  assert.deepEqual(tabIds(left), ["q", "w"]);
  assert.equal(left.groups[1].activeTabId, "b");
  const joined = check(moveTabToGroup(pinned, "w", right, 22));
  assert.equal(joined.groups.length, 1);
  assert.deepEqual(tabIds(joined), ["p", "q", "b", "w"]);
  assert.equal(joined.closed, base.closed);
  const splitAgain = check(moveTabToGroup(joined, "b", "new-right", 23));
  assert.equal(splitAgain.groups[0].id, right, "the surviving group keeps its id across a second split");

  const resized = deepFreeze(check(setSplitRatio(split, 0.63)));
  assert.equal(resized.splitRatio, 0.63);
  assert.equal(setSplitRatio(resized, 0.63), resized);
  assert.deepEqual(check(parseTabsState(serializeTabsState(resized))), resized);
  for (const ratio of [0, 1, -1, 2, NaN, Infinity, "0.5", null, undefined]) {
    assert.equal(setSplitRatio(resized, ratio), resized);
    assert.equal(check(parseTabsState({ ...resized, splitRatio: ratio })).splitRatio, 0.5);
    assert.throws(() => assertTabsInvariants({ ...resized, splitRatio: ratio }), /ratio/i);
  }
  const extra = { id: "third", activeTabId: "extra", tabs: [shellTab("extra", home)] };
  const tooMany = { ...resized, groups: [...resized.groups, extra] };
  assert.throws(() => assertTabsInvariants(tooMany), /two groups/);
  assert.deepEqual(check(parseTabsState(tooMany)), resized);
}

// Version 1 used the same key and carried the complete strip, including closed tabs.
{
  const { splitRatio, ...rest } = full;
  const legacy = deepFreeze({ ...rest, version: 1 });
  assert.equal(splitRatio, 0.5);
  const migrated = check(parseTabsState(JSON.stringify(legacy)));
  assert.equal(migrated.version, 2);
  assert.deepEqual(migrated, full);
  assert.deepEqual(check(parseTabsState(serializeTabsState(migrated))), migrated);
  const legacyGroups = check(parseTabsState({ ...twoGroups, activeGroupId: "side", version: 1, splitRatio: 0.7 }));
  assert.equal(legacyGroups.groups.length, 1);
  assert.equal(legacyGroups.splitRatio, 0.5);
  assert.equal(activeTab(legacyGroups).id, "c");
  assert.equal(tabIds(legacyGroups).length, 3);
}

// The entry guard considers only the two proposed live locations, across views and plugin keys.
{
  const wiki = loreAt(loreAria.entityId, "wiki");
  const embedded = { ...plugin, entityId: loreAria.entityId };
  assert.notEqual(tabIdentity(wiki), tabIdentity(embedded));
  assert.equal(sameLiveEntry(wiki, embedded), true);
  assert.equal(sameLiveEntry(embedded, { ...embedded, key: "other" }), true);
  assert.equal(sameLiveEntry(writing, plugin), false);
  assert.equal(sameLiveEntry(home, home), false);
  assert.equal(sameLiveEntry(loreAria, loreBran), false);
  const before = deepFreeze(
    check({
      ...twoGroups,
      groups: [
        {
          id: "main",
          activeTabId: "current",
          tabs: [
            shellTab("current", loreBran, { history: { back: [wiki], forward: [embedded] } }),
            shellTab("copy", wiki),
            shellTab("safe", settingsGeneral),
          ],
        },
        { id: "side", activeTabId: "owner", tabs: [shellTab("owner", loreAria)] },
      ],
    }),
  );
  const current = activeTab(before);
  assert.equal(conflictingEntryGroup(before, "main", embedded)?.id, "side");
  assert.equal(conflictingEntryGroup(before, "side", embedded), undefined);
  for (const proposal of [
    openTab(before, tabFor("another", embedded), 40),
    activateTab(before, "copy", 40),
    activateTabAt(before, 1, 40),
    activateRelativeTab(before, 1, 40),
    closeOtherTabs(before, "copy", 40),
    updateTab(before, "current", { location: wiki, title: "Wrong title" }),
    ...[shellHistoryBack, shellHistoryForward].map((navigate) => {
      const { target, history } = navigate(current.history, current.location);
      return updateTab(before, "current", { location: target, history });
    }),
  ]) {
    assert.equal(activeTab(check(proposal)).id, "owner");
    assert.deepEqual(proposal.groups[0], before.groups[0], "redirects preserve the source tab and its history");
    assert.deepEqual(proposal.closed, []);
  }
  const inactive = check(openTab(before, tabFor("another", embedded), 40, { activate: false }));
  assert.equal(activeTab(inactive).id, "current");
  assert.deepEqual(check(updateTab(before, "copy", { location: embedded })).groups[0].tabs[1].location, embedded);
  const reopened = check(reopenClosedTab({ ...before, closed: [shellTab("old", embedded)] }, 45));
  assert.equal(activeTab(reopened).id, "owner");
  assert.deepEqual(reopened.closed, []);
  assert.deepEqual(reopened.groups[0], before.groups[0]);

  const closed = check(closeTab(before, "current", 50, replacement));
  assert.equal(activeTab(closed).id, "safe");
  assert.equal(activeTab(closed).lastActiveAt, 50);
  assert.deepEqual(closed.closed, [current]);
  assert.equal(closed.groups[1], before.groups[1]);
  assert.equal(activeTab(check(discardTab(before, "current"))).id, "safe");
  assert.equal(activeTab(check(pruneTabs(before, (tab) => tab.id !== "current", replacement, 51))).id, "safe");
  const onlyCopy = check(pruneTabs(before, (tab) => tab.id === "copy" || tab.id === "owner", replacement, 52));
  assert.equal(activeTab(onlyCopy).location.kind, "home");
  assert.match(activeTab(onlyCopy).id, /^[0-9a-f-]{1,64}$/);
  assert.equal(onlyCopy.groups[1].activeTabId, "owner");
  assert.deepEqual(findTab(onlyCopy, "copy").tab.location, wiki);
  const pinnedCopy = check(setTabPinned(before, "copy", true));
  for (const bulk of [closeAllTabs(pinnedCopy, "current", 53, replacement), closeTabsToRight(pinnedCopy, "copy", 53)]) {
    assert.equal(activeTab(check(bulk)).location.kind, "home");
    assert.equal(findTab(bulk, "copy").tab.pinned, true);
    assert.deepEqual(
      bulk.closed.map((tab) => tab.id),
      ["current", "safe"],
    );
  }

  // A move is atomic. The old destination can safely give up ownership to an exposed neighbour.
  const moved = check(moveTabToGroup(before, "current", "side", 55));
  assert.equal(moved.groups[0].activeTabId, "copy");
  assert.equal(activeTab(moved).id, "current");
  const twins = deepFreeze(stripOf([shellTab("one", wiki), shellTab("two", embedded)], "one"));
  assert.equal(moveTabToGroup(twins, "one", "new-right", 56), twins);
  assert.equal(moveTabToGroup(twins, "two", "new-right", 56), twins);
  const splitTwins = deepFreeze(
    check({ ...twoGroups, activeGroupId: "side", groups: [twins.groups[0], twoGroups.groups[1]] }),
  );
  for (const id of ["one", "two"]) {
    const redirected = check(moveTabToGroup(splitTwins, id, "side", 57));
    assert.equal(activeTab(redirected).id, "one");
    assert.deepEqual(tabIds(redirected), ["one", "two"]);
    assert.equal(redirected.groups[1], splitTwins.groups[1]);
  }

  const collision = deepFreeze({
    ...before,
    activeGroupId: "side",
    groups: [{ ...before.groups[0], activeTabId: "copy" }, before.groups[1]],
  });
  assert.throws(() => assertTabsInvariants(collision), /same entry/);
  const restored = check(parseTabsState(JSON.stringify(collision)));
  assert.equal(activeTab(restored).id, "owner");
  assert.equal(restored.groups[0].activeTabId, "safe");
  assert.deepEqual(restored.groups[0].tabs, before.groups[0].tabs);
  const noAlternative = check(
    parseTabsState({ ...collision, activeGroupId: "main", closed: [shellTab("home", home)] }),
  );
  assert.equal(activeTab(noAlternative).id, "copy");
  assert.equal(noAlternative.groups[1].tabs.at(-1).location.kind, "home");
  assert.notEqual(noAlternative.groups[1].activeTabId, "home");
  assert.match(noAlternative.groups[1].activeTabId, /^[0-9a-f-]{1,64}$/);
  assert.match(noAlternative.closed[0].id, /^[0-9a-f-]{1,64}$/);
  assert.notEqual(noAlternative.groups[1].activeTabId, noAlternative.closed[0].id);
  const legacy = check(parseTabsState(stripOf([shellTab("home-2", plugin), shellTab("daea-0", home)], "home-2")));
  assert.match(activeTab(legacy).id, /^[0-9a-f-]{1,64}$/);
  assert.deepEqual(activeTab(legacy).location, plugin);
  const copies = Array.from({ length: TAB_GROUP_LIMIT }, (_, i) => shellTab(`conflict-${i}`, wiki));
  const recovered = check(
    parseTabsState({
      ...collision,
      groups: [{ ...collision.groups[0], tabs: copies, activeTabId: copies[0].id }, collision.groups[1]],
    }),
  );
  assert.equal(recovered.groups[0].tabs.length, TAB_GROUP_LIMIT);
  assert.equal(recovered.groups[0].tabs.at(-1).location.kind, "home");
  assert.deepEqual(recovered.closed, [copies.at(-1)]);
  assert.deepEqual(check(parseTabsState(serializeTabsState(noAlternative))), noAlternative);
}

console.log("shell tabs contracts ok");
