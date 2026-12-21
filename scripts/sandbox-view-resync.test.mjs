import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

import { compile } from "svelte/compiler";

// Position re-sync contract for SandboxView, which places a native plugin webview over its container:
// - the container is re-measured when anything above it moves it, not only when it resizes;
// - a scroll in any ancestor triggers a re-sync (capture listener on window, since scroll does not bubble);
// - a re-sync runs once fonts finish loading;
// - bounds identical to the last ones sent are not sent to the host again.
// The projection sandboxes (Lore graph, Chronology) are shell webviews, so they belong to the hidden set too.

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const sandboxPath = "src/lib/plugins/SandboxView.svelte";
const sandbox = await read(sandboxPath);
compile(sandbox, { filename: resolve(root, sandboxPath), css: "injected" });

const between = (source, start, end) => {
  const from = source.indexOf(start);
  assert.notEqual(from, -1, `source contains ${start}`);
  const to = source.indexOf(end, from + start.length);
  assert.notEqual(to, -1, `source contains ${end} after ${start}`);
  return source.slice(from, to);
};

const observation = between(sandbox, "function observePositionSources", "onMount(");
assert.match(observation, /observer\.observe\(node\)/, "the container and each ancestor are observed");
assert.match(observation, /node = node\.parentElement/, "the walk climbs through the ancestors");
assert.match(observation, /node !== document\.body/, "the walk stops at document.body");
assert.match(observation, /node\.previousElementSibling/, "preceding siblings of each node are observed");
assert.match(observation, /observer\.observe\(sibling\)/, "each preceding sibling is observed");
assert.doesNotMatch(
  sandbox,
  /querySelector<HTMLElement>\("\.topbar"\)/,
  "the .topbar observation is covered by the sibling of an ancestor",
);

const mounting = sandbox.slice(sandbox.indexOf("onMount("), sandbox.indexOf("</script>"));
const startup = between(mounting, "const mount = async () => {", "await mountWithPlan(");
assert.doesNotMatch(startup, /requestAnimationFrame/, "a hidden window can restore Writing without a paint");
assert.match(
  startup,
  /await tick\(\);[\s\S]*await mountReleased\(\);[\s\S]*currentBounds\(\)/,
  "the DOM and tab identity settle before measuring the mount",
);
assert.match(mounting, /observePositionSources\(observer\)/, "onMount observes position sources");
assert.match(
  mounting,
  /window\.addEventListener\("scroll", scheduleResize, \{ capture: true, passive: true \}\)/,
  "scroll is listened to in the capture phase on window",
);
assert.match(
  mounting,
  /window\.removeEventListener\("scroll", scheduleResize, \{ capture: true \}\)/,
  "the scroll listener is removed in teardown with the matching capture flag",
);
assert.match(mounting, /document\.fonts\?\.ready\.then\(\(\) => \{\s*if \(alive\) scheduleResize\(\);/);

const scheduling = between(sandbox, "function scheduleResize", "/**");
assert.match(scheduling, /resizeFrame = window\.requestAnimationFrame/, "re-syncs stay coalesced to one frame");
assert.match(scheduling, /if \(key === lastBoundsKey\) return;/, "unchanged rounded bounds skip the IPC call");
assert.ok(
  scheduling.indexOf("key === lastBoundsKey") < scheduling.indexOf("resizePluginWebview"),
  "the unchanged check runs before resizePluginWebview",
);
assert.match(
  sandbox,
  /createWebviewVisibility\(\s*syncBounds,[\s\S]*project\.setPluginWebviewVisible/,
  "folded children get their restored bounds before showing",
);
assert.match(scheduling, /visibility\.resize\(\)/, "hidden children keep their last bounds");
assert.match(
  scheduling,
  /await project\.resizePluginWebview\(pluginId, instanceId, bounds\);\s*lastBoundsKey = key;/,
  "bounds are recorded only after IPC succeeds",
);
assert.match(mounting, /visibility.dispose\(\)/);
assert.match(mounting, /lastBoundsKey = boundsKey\(bounds\);/, "the bounds sent on mount are recorded");
assert.match(mounting, /lastBoundsKey = null;/, "a mount starts with no bounds recorded");

const shell = await read("src/routes/+page.svelte");
const locationView = await read("src/lib/location/LocationView.svelte");
const store = await read("src/lib/location/location-store.svelte.ts");
const projections = await read("src/lib/location/projection-sandboxes.ts");
for (const pluginId of ["daena.lore", "daena.timeline"]) {
  assert.match(
    projections,
    new RegExp(`pluginId: "${pluginId.replace(".", "\\.")}"`),
    `${pluginId} is a projection sandbox`,
  );
}
const projectionKey = between(store, "projectionSandboxKey(): ProjectionSandboxKey", "/** True while");
assert.match(projectionKey, /sandboxView\.renderer !== "webview"/, "projection sandboxes are sandboxView webviews");
const opener = between(store, "async openProjection()", "\n  }\n");
assert.match(opener, /renderer: "webview"/, "openProjection opens the projection as a webview sandbox view");
const embedded = between(shell, "function shownWebviewFor", "function webviewVisibleFor");
assert.match(embedded, /sandboxView\?\.renderer === "webview"[\s\S]*pluginId: store\.sandboxView\.plugin\.id/);
assert.match(sandbox, /instanceId: string/, "SandboxView requires instanceId");
assert.match(sandbox, /resizePluginWebview\(pluginId, instanceId, bounds\)/);
assert.match(sandbox, /unmountPluginWebview\(mountedPluginId, mountedInstanceId\)/);
assert.match(sandbox, /mountPluginWebview\(\s*mountedPluginId,\s*mountedInstanceId,/);
assert.doesNotMatch(sandbox, /closePluginWebview/, "teardown must not close every instance of the plugin");

const client = await read("src/lib/project/client.ts");
for (const name of [
  "mountPluginWebview",
  "postPluginWebviewMessage",
  "setPluginWebviewVisible",
  "resizePluginWebview",
  "unmountPluginWebview",
]) {
  const signature = client.slice(client.indexOf(`${name}:`), client.indexOf(`${name}:`) + 400);
  assert.match(signature, /instanceId/, `${name} takes instanceId`);
}
assert.match(client, /closePluginWebview: \(pluginId: string\) =>/, "closePluginWebview stays plugin-scoped");

function listener(source, start, end) {
  return between(source, start, end);
}
const mapsState = listener(
  shell,
  "listen<{ mapEntityId: string; status: string; detail: unknown; instanceId?: unknown }>(",
  "let unlistenMapsSelection",
);
assert.match(mapsState, /forWebview\(shownWebviews, "daena.maps", event.payload\)\?\.handleMapsState/);
const mapsSelection = listener(
  shell,
  'listen<{ mapEntityId: string; anchor: unknown; instanceId?: unknown }>("maps-selection"',
  "let unlistenLanguageState",
);
assert.match(mapsSelection, /forWebview\(shownWebviews, "daena.maps", event.payload\)\?\.handleMapsSelection/);
for (const name of ["language", "writing"]) {
  const state = listener(shell, 'listen<WebviewStatePayload>("' + name + '-state"', ".then((cleanup)");
  const route = state.indexOf(
    "locations.forWebview(shownWebviews, " + name.toUpperCase() + "_PLUGIN_ID, event.payload)",
  );
  assert.ok(route >= 0 && route < state.indexOf("const message = parse"), name + " routes before parsing");
}
assert.equal(
  (locationView.match(/\{#key shownWebviewInstance\}/g) ?? []).length,
  4,
  "each embedded view remounts on the tab id",
);

// A tab switch changes the active tab (the instance) before it restores the target location. Views wait for the
// restore to finish, so a view that is about to be replaced never creates a webview for the wrong tab.
assert.match(sandbox, /holdMount\?: boolean/, "SandboxView takes holdMount");
assert.ok(
  sandbox.indexOf("await mountReleased();") < sandbox.indexOf("await mountWithPlan("),
  "the mount waits for holdMount before it touches the webview",
);
assert.equal(
  locationView.match(/holdMount=\{shellNavigationBusy\}/g)?.length,
  4,
  "each embedded view holds its mount while a tab switch restores",
);

console.log("sandbox view resync: ok");
