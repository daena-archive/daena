import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { stripTypeScriptTypes } from "node:module";
import vm from "node:vm";
import { bindGraphNavigation } from "../packages/modules/lore/src/graph-navigation.ts";
import {
  defaultHiddenGraphRelations,
  isHouseGraphRelation,
  relationTypeLabel,
} from "../packages/modules/lore/src/graphFilters.ts";

assert.equal(isHouseGraphRelation("family_parent_of"), true);
assert.equal(isHouseGraphRelation("family_partner_with"), true);
assert.equal(isHouseGraphRelation("family_member_of"), true);
assert.equal(isHouseGraphRelation("family_godparent_of"), true);
assert.equal(isHouseGraphRelation("located_in"), false);
assert.equal(isHouseGraphRelation("member_of"), false);

const hidden = defaultHiddenGraphRelations(["located_in", "family_parent_of", "ally_of", "family_partner_with"]);
assert.deepEqual([...hidden].sort(), ["family_parent_of", "family_partner_with"]);
assert.equal(relationTypeLabel("family_parent_of"), "Parent");
assert.equal(relationTypeLabel("located_in"), "located in");

const source = await readFile(new URL("../packages/modules/lore/src/index.ts", import.meta.url), "utf8");
assert.match(source, /aria-label", "Zoom out"/);
assert.match(source, /aria-label", "Zoom in"/);
assert.match(source, /zoomOutButton, zoomInButton, fitButton/);

// A tab ID survives closing and reopening the graph. A lookup from its previous view must not.
{
  const page = await readFile(new URL("../src/routes/+page.svelte", import.meta.url), "utf8");
  const handler = page.match(/async function openGraphEntity\([\s\S]*?\n\}/)[0];
  const entity = { id: "entry", entity_type: "daena.lore:person" };
  const payload = { pluginId: "daena.lore", instanceId: "tab", entityId: entity.id };
  const read = Promise.withResolvers();
  const opened = [];
  const store = {
    sandboxView: { id: "graph" },
    projectionSandboxOpen: (key) => key === "lore" && store.sandboxView?.id === "graph",
    selectSearchResult: (target) => opened.push(target.id),
  };
  const context = {
    ready: true,
    modalOverlayOpen: false,
    shellNavigationBusy: false,
    projectTransitionBusy: false,
    closingWebviews: false,
    projectInfo: { root: "project" },
    project: { getEntity: () => read.promise },
    entities: [],
    locations: { tab: () => ({ id: payload.instanceId }), redirectEntry: () => false },
    sectionForEntityType: () => "lore",
    focusedLocation: () => store,
    focusWebviewOwner: () => store,
    visibleWebviewOwner: () => store,
    openInNewTab: (navigate, options, owner) => navigate(owner),
    friendlyError: (cause) => {
      throw cause;
    },
  };
  vm.runInNewContext(stripTypeScriptTypes(handler), context);
  const pending = context.openGraphEntity(payload);
  store.sandboxView = null;
  store.sandboxView = { id: "graph" };
  read.resolve(entity);
  await pending;
  assert.deepEqual(opened, [], "stale graph request");
  assert.equal(context.entities.length, 0);
  await context.openGraphEntity(payload);
  assert.deepEqual(opened, [entity.id], "a request from the new graph still works");
}

for (const mac of [true, false]) {
  const window = (globalThis.window = new EventTarget());
  const canvas = new EventTarget();
  canvas.getBoundingClientRect = () => ({ left: 150, top: 250 });
  canvas.contains = (target) => target === window;
  let hidden = false;
  let zoom = 1;
  const node = {
    id: () => "entry",
    hasClass: (name) => name === "type-hidden" && hidden,
    renderedPosition: () => ({ x: 35, y: 35 }),
    renderedOuterWidth: () => 50 * zoom,
    renderedOuterHeight: () => 30 * zoom,
  };
  let tap;
  const graph = {
    zoom: () => zoom,
    on: (type, selector, handle) => {
      assert.deepEqual([type, selector], ["tap", "node"]);
      tap = (originalEvent) => handle({ target: node, originalEvent });
    },
    nodes: () => ({ not: () => (hidden ? [] : [node]) }),
  };
  const abort = new AbortController();
  const actions = [];
  bindGraphNavigation(
    canvas,
    graph,
    mac,
    abort.signal,
    (n) => actions.push("inspect:" + n.id()),
    (id) => actions.push("open:" + id),
  );
  const modified = { button: 0, metaKey: mac, ctrlKey: !mac };
  tap({ button: 0 });
  tap({ button: 0, metaKey: !mac, ctrlKey: mac });
  tap(undefined);
  tap(modified);
  assert.deepEqual(actions.splice(0), ["inspect:entry", "inspect:entry", "inspect:entry", "open:entry"]);
  const mouse = (type, clientX = 180, button = 1, clientY = 285) => {
    const event = Object.assign(new Event(type, { cancelable: true }), { button, clientX, clientY });
    (type === "mousedown" ? canvas : window).dispatchEvent(event);
    return event.defaultPrevented;
  };
  assert.ok(mouse("mousedown"));
  mouse("mouseup", 181);
  assert.deepEqual(actions.splice(0), ["open:entry"]);
  for (zoom of [0.5, 1, 2]) {
    for (const dx of [-1, 1])
      for (const dy of [-1, 1]) {
        const corner = (type, inset) => mouse(type, 185 + dx * (25 - inset) * zoom, 1, 285 + dy * (15 - inset) * zoom);
        assert.equal(corner("mousedown", 1), false, "empty rounded corner");
        corner("mouseup", 1);
        assert.deepEqual(actions, []);
        assert.ok(corner("mousedown", 4), "inside rounded corner");
        corner("mouseup", 4);
        assert.deepEqual(actions.splice(0), ["open:entry"]);
      }
  }
  zoom = 1;
  mouse("mousedown", 164, 1, 274);
  mouse("mouseup", 162, 1, 272);
  assert.deepEqual(actions, [], "a short release outside the arc cancels the click");
  mouse("mousedown", 180, 2);
  mouse("mouseup", 180, 2);
  mouse("mousedown", 50);
  mouse("mouseup", 50);
  mouse("mousedown");
  mouse("mousemove", 190);
  mouse("mouseup");
  mouse("mousedown");
  mouse("mouseup", 190);
  mouse("mousedown");
  window.dispatchEvent(new Event("blur"));
  mouse("mouseup");
  hidden = true;
  tap(modified);
  mouse("mousedown");
  mouse("mouseup");
  hidden = false;
  abort.abort();
  mouse("mousedown");
  mouse("mouseup");
  assert.deepEqual(actions, []);
  delete globalThis.window;
}
console.log("lore graph filters and navigation passed");
