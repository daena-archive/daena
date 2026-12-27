import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { stripTypeScriptTypes } from "node:module";
import vm from "node:vm";
import { Window } from "happy-dom";
import cytoscape from "cytoscape";
import { relationshipDescription } from "../packages/modules/relationship-copy.ts";
import { appendMapAction } from "../packages/modules/map-action.ts";
import { bindGraphNavigation } from "../packages/modules/lore/src/graph-navigation.ts";
import {
  connectionLabel,
  graphCounts,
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

for (const verb of ["created", "owned"]) {
  assert.equal(connectionLabel(verb + "_by", "Nora", "Lantern", true), `Lantern · ${verb} by · Nora`);
  assert.equal(connectionLabel(verb + "_by", "Lantern", "Nora", false), `${verb} by · Nora`);
}
assert.equal(graphCounts(0, 4, 0, 2), "0 of 4 entities · 0 of 2 links visible");
assert.equal(graphCounts(2, 4, 0, 2), "2 of 4 entities · 0 of 2 links visible");
const hidden = defaultHiddenGraphRelations(["located_in", "family_parent_of", "ally_of", "family_partner_with"]);
assert.deepEqual([...hidden].sort(), ["family_parent_of", "family_partner_with"]);
assert.equal(relationTypeLabel("family_parent_of"), "Parent");
assert.equal(relationTypeLabel("located_in"), "located in");

const source = await readFile(new URL("../packages/modules/lore/src/index.ts", import.meta.url), "utf8");
assert.match(source, /aria-label", t\("Zoom out"\)/);
assert.match(source, /aria-label", t\("Zoom in"\)/);
assert.match(source, /zoomOutButton, zoomInButton, fitButton/);

// Mount the plugin with a real headless Cytoscape graph in the DOM harness.
{
  const window = new Window();
  const { document } = window;
  const root = document.createElement("div");
  document.body.append(root);
  let graph, subtitle;
  const context = {
    document,
    window,
    performance,
    relationshipDescription,
    appendMapAction,
    graphLabels: () => {},
    typeIcon: () => document.createElement("span"),
    navigator: window.navigator,
    Node: window.Node,
    ResizeObserver: window.ResizeObserver,
    AbortController: window.AbortController,
    bindGraphNavigation: (...args) => {
      const previous = globalThis.window;
      globalThis.window = window;
      try {
        return bindGraphNavigation(...args);
      } finally {
        if (previous) globalThis.window = previous;
        else delete globalThis.window;
      }
    },
    relationTypeLabel,
    connectionLabel,
    graphCounts,
    defaultHiddenGraphRelations,
    get: (value) => value,
    t: (source, values) =>
      values
        ? source.replace(/\{(\w+)\}/g, (token, key) => (Object.hasOwn(values, key) ? String(values[key]) : token))
        : source,
    schemaLabels: { relationship: relationTypeLabel, type: (id) => id },
    messages: { loreTypes: {} },
    loreTypeLabel: (_catalog, _id, fallback) => fallback,
    headless: ({ elements }) => (graph = cytoscape({ headless: true, layout: { name: "preset" }, elements: structuredClone(elements) })),
  };
  const program = source
    .replace(/^import .*$/gm, "")
    .replace("export function mountLoreGraph", "function mountLoreGraph")
    .replace('await import("cytoscape")', "{default:headless}");
  // Cytoscape compares position objects to its own Object constructor.
  // Compile in this realm so it accepts the projection's coordinates.
  const mount = vm.compileFunction(stripTypeScriptTypes(program) + "\nreturn mountLoreGraph;", Object.keys(context));
  const mountLoreGraph = mount(...Object.values(context));
  const entries = [
    { id: "a", name: "Lantern", type: "artifact" },
    { id: "b", name: "Nora", type: "person" },
  ];
  const links = ["created_by", "owned_by"].map((type) => ({ id: type, type, sourceId: "a", targetId: "b" }));
  let locations = [];
  const opened = [];
  let enabled = false;
  const cleanup = mountLoreGraph(root, {
    module: { schemas: [] },
    listEntities: async () => entries,
    listRelationships: async () => links,
    mapsNavigationEnabled: () => enabled,
    listLocations: async (id) => id === "b" ? locations : [],
    focusEntity: async () => {
      if (!locations.length) throw Error("not-on-map");
      if (locations.length === 1) return { mapEntityId: "one", linkId: "l1" };
      return { status: "multiple-links", locations };
    },
    openMap: async (link) => opened.push(link),
    reportSurfaceMeta: (meta) => (subtitle = meta.subtitle),
  });
  try {
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(subtitle, "2 of 2 entities · 2 of 2 links visible", root.textContent.slice(-120));
    graph.getElementById("b").emit("tap");
    const details = root.querySelector(".lore-graph-details");
    assert.match(details.textContent, /Nora created Lantern/);
    const settled = () => new Promise((resolve) => setImmediate(resolve));
    const mapButton = () => details.querySelector(".lore-graph-map-button");
    const inspect = (id) => graph.getElementById(id).emit("tap");
    assert.equal(mapButton(), null);
    enabled = true;
    inspect("b");
    await settled();
    assert.equal(mapButton(), null);
    locations = [{ id: "l1", mapEntityId: "one" }];
    inspect("b");
    inspect("a");
    await settled();
    assert.equal(mapButton(), null, "late results belong to the previous selection");
    inspect("b");
    await settled();
    mapButton().click();
    await settled();
    assert.deepEqual(opened, [], "single-link navigation is handled by focusEntity");
    locations.push({ id: "l2", mapEntityId: "two" });
    mapButton().click();
    await settled();
    assert.deepEqual(opened, [{ mapEntityId: "one", linkId: "l1" }]);
    locations = [];
    mapButton().click();
    await settled();
    assert.match(details.querySelector('[role="status"]').textContent, /no longer available/);
    assert.equal(graph.nodes(".selected")[0].id(), "b");
    const before = graph.nodes().map((node) => ({ ...node.position() }));
    const pan = { ...graph.pan() };
    for (const input of root.querySelectorAll('input[type="checkbox"]')) input.click();
    assert.match(details.textContent, /0 connections/);
    assert.deepEqual(graph.nodes().map((node) => node.position()), before);
    assert.deepEqual(graph.pan(), pan);
    assert.equal(graph.nodes(".selected")[0].id(), "b");
    assert.match(subtitle, /0 of 2 links/);
    for (const button of root.querySelectorAll(".lore-graph-legend-item")) button.click();
    assert.match(subtitle, /0 of 2 entities/);
    const empty = root.querySelector(".lore-graph-empty");
    assert.equal(empty.hidden, false);
    empty.querySelector("button").click();
    assert.equal(empty.hidden, true);
    assert.match(subtitle, /2 of 2 entities · 2 of 2 links/);

    // The hub keeps incoming and outgoing directed links on opposite
    // sides. A rename on return must leave even a dragged entry in place.
    entries.push({ id: "c", name: "Harbour", type: "place" });
    links.pop();
    links.push({ id: "born_in", type: "born_in", sourceId: "b", targetId: "c" });
    const refresh = async () => {
      window.dispatchEvent(new window.Event("daena:language"));
      await new Promise((resolve) => setImmediate(resolve));
    };
    await refresh();
    [...root.querySelectorAll("button")].find((button) => button.textContent === "Rearrange").click();
    assert.ok(graph.$id("a").position("x") < graph.$id("b").position("x"));
    assert.ok(graph.$id("c").position("x") > graph.$id("b").position("x"));
    graph.$id("c").position({ x: 418, y: 72 });
    graph.$id("b").emit("tap");
    entries[1].name = "Nora Hill";
    await refresh();
    assert.match(root.querySelector(".lore-graph-details").textContent, /Nora Hill/);
    assert.deepEqual(graph.$id("c").position(), { x: 418, y: 72 });
  } finally {
    cleanup();
    await window.happyDOM.close();
  }
}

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
