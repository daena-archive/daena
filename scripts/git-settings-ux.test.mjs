import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { checkReviewActions, loadControlStyles } from "./control-styles.mjs";

const source = await readFile(new URL("../src/lib/GitSettingsPanel.svelte", import.meta.url), "utf8");

const createSnapshot = source.indexOf('<h3>{$ui("Create snapshot")}</h3>');
const snapshotHistory = source.indexOf('<h3>{$ui("Snapshot history")}</h3>');
const repositoryTools = source.indexOf('<strong>{$ui("Backup & repository")}</strong>');

assert.ok(createSnapshot >= 0, "the primary Create snapshot workflow is present");
assert.ok(snapshotHistory > createSnapshot, "snapshot history follows snapshot creation");
assert.ok(repositoryTools > snapshotHistory, "sync and repository tools remain secondary to history");

assert.match(source, /aria-expanded=\{changesExpanded\}/, "the change selection can collapse");
assert.match(source, /aria-expanded=\{messageExpanded\}/, "the snapshot message editor can collapse");
assert.match(source, /commitMessageTitle \|\| \$ui\("Add a message"\)/, "a collapsed message keeps its title visible");
assert.match(source, /snapshotBlockReason/, "the primary action exposes a concrete block reason");
assert.match(source, /Suggest message/, "deterministic message suggestions remain available");
assert.match(source, /Write with AI/, "the optional AI action has an explicit label");

assert.match(source, /toggleHistoryMessage\(entry\.hash\)/, "history rows expand on demand");
assert.match(source, /Review changes/, "expanded history exposes snapshot review");
assert.match(source, /Restore this snapshot…/, "restore remains explicit and destructive");
assert.match(source, /await selectSnapshotChange\(firstChangedPath\)/, "snapshot review selects the first change");
assert.match(source, /<summary>\{\$ui\("Technical details"\)\}<\/summary>/, "commit hashes stay behind a disclosure");
assert.match(
  source,
  /<summary>\{\$ui\("Show stored path"\)\}<\/summary>/,
  "stored file paths stay behind a disclosure",
);

assert.match(source, /aria-expanded=\{repositoryExpanded\}/, "sync and repository tools can collapse");
assert.match(source, /Condense history…/, "history maintenance remains available in repository tools");

assert.doesNotMatch(source, /console\.\w+\([^)]*\[Snapshots AI\]/, "snapshot prompts must stay out of logs");
assert.match(
  source,
  /aiGenerateText\(root, instruction, context, undefined, undefined, 0, false\)/,
  "AI snapshot messages stay scoped to the selected diff and style examples",
);
assert.match(
  source,
  /await project\.gitWorktreeDiff\(paths\);\s*if \(!current\(\)\) return;/,
  "a superseded diff cannot launch an AI request",
);
console.log("snapshot settings UX contracts passed");

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/git-settings");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: {
      entry: resolve(root, "scripts/git-settings-entry.ts"),
      formats: ["es"],
      fileName: () => "panel.js",
      cssFileName: "panel",
    },
  },
});
const window = new Window();
const { document } = window;
await loadControlStyles(document, resolve(outDir, "panel.css"));
function checkReaderButtons() {
  const buttons = document.querySelectorAll("dialog .quiet-button");
  assert.ok(buttons.length >= 4);
  const zoom = document.querySelector("dialog button[aria-label='Zoom in']");
  zoom.focus();
  assert.equal(document.activeElement, zoom);
  assert.equal(window.getComputedStyle(zoom).outlineStyle, "solid");
  for (const button of buttons) {
    const style = window.getComputedStyle(button);
    assert.equal(style.display, "inline-flex", button.textContent);
    assert.equal(style.borderRadius, "6px", button.textContent);
    assert.equal(style.cursor, button.disabled ? "not-allowed" : "pointer", button.textContent);
  }
}
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const {
  mount,
  unmount,
  flushSync,
  Panel,
  project,
  setDisplayLanguage,
  monitorBackup,
  refreshBackup,
  backupView,
  backupSummary,
} = await import(pathToFileURL(resolve(outDir, "panel.js")).href);

const path = "entities/coast/document.md";
const calls = [];
let phase = "conflict";
Object.assign(project, {
  gitToolInfo: async () => ({ available: true }),
  gitStatus: async () => ({
    branch: "main",
    repository: true,
    unmerged_paths: phase === "conflict" ? [path] : [],
  }),
  gitLog: async () => [
    { hash: "abc1234", date: "2026-01-02", subject: "First snapshot", author: "Writer", parents: [] },
  ],
  gitRemoteList: async () => [],
  listEntities: async () => [{ id: "coast", name: "Coast" }],
  gitStagingPreview: async () => {
    calls.push("preview");
    if (phase === "portable") throw new Error("Checkpoint changed");
    return {
      staging_paths: [],
      staged_paths: [path],
      diagnostics: [],
      ready: phase === "done",
      merge_token: phase === "merge" ? "index" : null,
    };
  },
  gitReviewConflict: async (file) => {
    calls.push(file);
    return { token: "review", current: "Local coast", incoming: "<b>Incoming coast</b>", working: "Manual edit" };
  },
  gitResolveConflict: async (...args) => {
    calls.push(args);
    phase = "portable";
  },
  gitFinishMerge: async (...args) => {
    calls.push(args);
    phase = "done";
    return project.gitStatus();
  },
});
const errors = [];
const panel = mount(Panel, {
  target: document.body,
  props: {
    projectOpen: true,
    projectId: "/example",
    beforeWrite: async () => (calls.push("flush"), true),
    onError: (error) => errors.push(error),
    onReviewPortable: async () => {
      phase = "merge";
    },
  },
});
async function settle() {
  flushSync();
  await new Promise((resolve) => setImmediate(resolve));
  flushSync();
}
async function click(label) {
  const button = [...document.querySelectorAll("button")].find((el) => el.textContent.trim() === label);
  assert.ok(button && !button.disabled, label);
  button.click();
  await settle();
}
await settle();
assert.deepEqual(calls, [], "do not flush a conflicted checkout for a staging preview");
assert.match(document.body.textContent, /Coast · Document/);
checkReviewActions(document, "Compare");
await click("Compare");
checkReviewActions(document, "Close", "Use current…", "Use incoming…", "Use working file…");
assert.match(document.body.textContent, /Local coast/);
assert.match(document.body.textContent, /<b>Incoming coast<\/b>/);
assert.equal(document.querySelector("pre b"), null);
await click("Use current…");
await click("Cancel");
assert.deepEqual(calls, [path]);
await click("Use incoming…");
await click("Save copies and stage");
assert.deepEqual(calls.slice(-2), [[path, "review", "incoming"], "preview"]);
assert.match(document.body.textContent, /Checkpoint changed/);
assert.match(document.body.textContent, /First snapshot/);
await click("Review portable files");
assert.match(document.body.textContent, /entities\/coast\/document.md/);
await click("Finish merge and create snapshot");
assert.deepEqual(calls.slice(-3), ["flush", ["index", "Merge project changes"], "preview"]);
assert.match(document.body.textContent, /Create snapshot/);
assert.deepEqual(errors, []);
await unmount(panel);

console.log("Rendered snapshot conflict comparison, cancellation, portable review and merge passed");

// Exercise the same panel from an uninitialized project through a stale
// creation attempt, a retry and browsing across a history page boundary.
const history = Array.from({ length: 51 }, (_, index) => ({
  hash: (51 - index).toString(16).padStart(40, "0"),
  subject: index === 50 ? "Before the flood" : "Coast revision " + (51 - index),
  author: "Ada",
  date: "2026-03-01T09:10:12Z",
  parents: index === 50 ? [] : [(50 - index).toString(16).padStart(40, "0")],
}));
let enabled = false;
let attempt = 0;
let saved = false;
const selected = [];
const historyCalls = [];
let failRead = false;
let rejectSubset = true;
let loadingRequest;
let cancelled;
let lateRead;
let lateTerrain;
const mapReads = [];
const png =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M/wHwAF/gL+Xw5jlQAAAABJRU5ErkJggg==";
const mapAsset = (entity_id, id) => ({
  entity_id,
  id,
  namespace: "maps",
  path: "assets/maps/" + id,
  filename: id,
  size: 1,
});
const mapField = (entity_id, key, value) => ({ entity_id, namespace: "maps", key, value });
Object.assign(project, {
  gitStatus: async () => ({ repository: enabled, unmerged_paths: [], branch: "main" }),
  gitInit: async () => {
    enabled = true;
    return project.gitStatus();
  },
  gitLog: async (anchor, offset = 0) => {
    historyCalls.push([anchor, offset]);
    return saved ? history.slice(offset, offset + 50) : [];
  },
  gitStagingPreview: async () => ({
    staging_paths: saved ? [] : [path, "assets/files/map.png"],
    ready: true,
    file_status: { [path]: "Added", "assets/files/map.png": "Added" },
    review_token: "preview-" + attempt,
  }),
  gitWorktreeDiff: async ([file]) => (file === path ? "+New writing" : ""),
  gitCommit: async (message, files, token) => {
    selected.push([message, files, token]);
    if (!attempt++) throw new Error("Files changed since review");
    if (attempt === 2)
      throw new Error("error: cannot run gpg: No such file or directory\nerror: gpg failed to sign the data");
    saved = true;
    return project.gitStatus();
  },
  gitShowMessage: async () => "Before the flood\n\nRead this first",
  gitShowChanges: async () => [{ path, status: "D", entity_name: "Original coast" }],
  gitShowDiff: async () => "-Deleted text",
  gitInspectSnapshot: async (_root, _request, hash, files) => {
    if (hash) return ["Missing linked entry in Old town"];
    assert.deepEqual(files, [path]);
    if (rejectSubset) throw new Error("Missing attachment map.png");
    return [];
  },
  gitCancelSnapshot: async (id) => (cancelled = id),
  gitSnapshotMapAsset: async (hash, root, request, map, asset) => {
    mapReads.push({ hash, root, request, map, asset });
    if (asset === "terrain") return lateTerrain ?? png;
    throw new Error("Unavailable source");
  },
  gitOpenSnapshot: async (hash, root, requestId) => {
    assert.equal(root, "/history");
    if (lateRead) {
      loadingRequest = requestId;
      return lateRead;
    }
    assert.equal(hash, history[50].hash);
    if (failRead) throw new Error("Missing asset");
    return {
      name: "Historic world",
      snapshot: {
        entities: [
          { id: "coast", name: "Original coast", entity_type: "daena.maps:world-map" },
          { id: "board", name: "Island board", entity_type: "daena.maps:canvas" },
          { id: "island", name: "Island drawing", entity_type: "daena.maps:world-map" },
          { id: "planet", name: "Earlier Earth", entity_type: "daena.maps:world-map" },
          { id: "broken", name: "Older world", entity_type: "daena.maps:world-map" },
          { id: "town", name: "Old town" },
        ],
        documents: [{ entity_id: "coast", body: "<img src=x> Tide pools and [[]](town)" }],
        fields: [
          { entity_id: "town", key: "Harbor", namespace: "town", value: "North" },
          mapField("board", "canvasLayout", {
            schemaVersion: 1,
            frames: [
              { id: "frame1", mapId: "island", x: -320, y: 40, width: 320, height: 200 },
              { id: "frame2", mapId: "coast", x: 0, y: 40, width: 320, height: 200 },
              { id: "frame3", mapId: "lost", x: 0, y: 240, width: 320, height: 200 },
            ],
          }),
          mapField("island", "map", {
            schemaVersion: 1,
            provider: { id: "daena-openlayers" },
            sourceAssetId: "island-source",
            coordinateSpace: {
              kind: "world",
              origin: "bottom-left",
              units: { id: "unit", label: "Units" },
              extent: [0, 0, 100, 50],
            },
          }),
          mapField("island", "layers", {
            layers: [
              {
                id: "paint",
                kind: "raster",
                name: "Paint",
                defaultVisible: true,
                rasterAssetId: "painted",
                opacity: 0.7,
                order: 0,
              },
              {
                id: "cities",
                kind: "vector",
                name: "Cities",
                defaultVisible: true,
                style: { fill: "#128044" },
                order: 1,
              },
            ],
          }),
          mapField("planet", "map", {
            schemaVersion: 1,
            provider: { id: "daena-physical" },
            sourceAssetId: "terrain",
            authoredSourceAssetId: "overlay",
          }),
          mapField("planet", "layers", {
            layers: [
              { id: "ocean", kind: "vector", name: "Ocean" },
              { id: "currents", kind: "vector", name: "Currents", defaultVisible: false },
              { id: "humidity", kind: "vector", name: "Humidity", defaultVisible: false },
              { id: "ports", kind: "vector", name: "Ports" },
            ],
          }),
          mapField("broken", "map", {
            schemaVersion: 1,
            provider: { id: "daena-physical" },
            sourceAssetId: "missing",
            authoredSourceAssetId: "gone",
          }),
          {
            entity_id: "coast",
            namespace: "maps",
            key: "map",
            value: {
              schemaVersion: 1,
              provider: { id: "daena-openlayers" },
              sourceAssetId: "source",
              backgrounds: [{ assetId: "photo", visible: true, opacity: 0.8, extent: [10, 5, 90, 45] }],
              coordinateSpace: { kind: "image", origin: "top-left", units: "pixels", extent: [0, 0, 100, 50] },
            },
          },
          {
            entity_id: "coast",
            namespace: "maps",
            key: "layers",
            value: { layers: [{ id: "cities", name: "Cities", kind: "vector", defaultVisible: true }] },
          },
        ],
        relationships: [{ source_id: "town", target_id: "coast", relationship_type: "near" }],
        assets: [
          mapAsset("coast", "photo"),
          mapAsset("coast", "source"),
          mapAsset("island", "island-source"),
          mapAsset("island", "painted"),
          mapAsset("planet", "terrain"),
          mapAsset("planet", "overlay"),
          mapAsset("broken", "missing"),
        ],
        module_records: [],
      },
      images: { "assets/maps/photo": png, "assets/maps/painted": png },
      maps: {
        "island-source": JSON.stringify({
          type: "FeatureCollection",
          features: [
            {
              id: "cape",
              geometry: {
                type: "Polygon",
                coordinates: [
                  [
                    [0, 0],
                    [100, 0],
                    [50, 50],
                    [0, 0],
                  ],
                ],
              },
              properties: { daena: { layerId: "base" } },
            },
            {
              id: "town",
              geometry: { type: "Point", coordinates: [50, 12] },
              properties: {
                daena: { name: "Town", layerId: "cities", style: { stroke: "url(https://example.invalid/paint)" } },
              },
            },
          ],
        }),
        overlay: JSON.stringify({
          type: "FeatureCollection",
          features: [
            {
              id: "dock",
              geometry: { type: "Point", coordinates: [-90, 45] },
              properties: { daena: { name: "Dock", layerId: "ports" } },
            },
          ],
        }),
        source: JSON.stringify({
          type: "FeatureCollection",
          features: [
            {
              type: "Feature",
              id: "1",
              geometry: { type: "Point", coordinates: [50, 12] },
              properties: { daena: { layerId: "cities", name: "Old port" } },
            },
          ],
        }),
      },
    };
  },
});
let device = { automatic: null, receipts: [], notice: null };
project.gitBackupStatus = async () => structuredClone(device);
let stopMonitoring = monitorBackup("/history");
const overviewUpdates = [];
const app = mount(Panel, {
  target: document.body,
  props: {
    projectOpen: true,
    aiEnabled: true,
    onStatusChange: (status) => overviewUpdates.push(status?.repository),
    projectId: "/history",
    onError: (e) => errors.push(e),
    beforeWrite: async () => true,
  },
});
await settle();
assert.deepEqual(overviewUpdates, [false], "mounting Snapshots keeps the previous status until the read completes");
await click("Enable snapshots");
assert.equal(overviewUpdates.at(-1), true);
assert.match(document.body.textContent, /No snapshots yet/);
assert.equal(document.querySelectorAll(".git-change-list input:checked").length, 2);
// Change selection both before a request id arrives and after the first token.
{
  const cancelledRequests = [];
  let emit;
  window.__TAURI_INTERNALS__ = {
    transformCallback(callback) {
      emit = (payload) => callback({ payload });
      return 1;
    },
    invoke: async () => 1,
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  project.aiCancelText = async (id) => cancelledRequests.push(id);
  project.aiPollText = async () => [];
  const toggleFile = async () => {
    document.querySelectorAll(".git-change-list input")[1].click();
    await settle();
  };
  const start = Promise.withResolvers();
  project.aiGenerateText = () => start.promise;
  await click("Write with AI");
  await toggleFile();
  start.resolve("early");
  await settle();
  assert.deepEqual(cancelledRequests, ["early"]);
  assert.match(document.body.textContent, /selection changed/i);
  await toggleFile();
  project.aiGenerateText = async () => "stream";
  await click("Write with AI");
  emit({ requestId: "stream", sequence: 1, phase: "delta", delta: "Golden Quay" });
  await settle();
  assert.equal(document.querySelector("#git-commit-message").value, "Golden Quay");
  await toggleFile();
  emit({ requestId: "stream", sequence: 2, phase: "completed", output: "Golden Quay" });
  await settle();
  assert.equal(document.querySelector("#git-commit-message").value, "");
  assert.deepEqual(cancelledRequests, ["early", "stream"]);
  await toggleFile();
  project.aiGenerateText = async () => {
    throw new Error("RemoteContextDenied");
  };
  await click("Write with AI");
  assert.match(document.body.textContent, /Project → AI → Allow remote provider/);
  delete window.__TAURI_INTERNALS__;
  delete window.__TAURI_EVENT_PLUGIN_INTERNALS__;
}
document.querySelectorAll(".git-change-list input")[1].click();
await settle();
assert.match(document.body.textContent, /Partial snapshot · 1 omitted/);
document.querySelector(".inspect").click();
await settle();
assert.match(document.body.textContent, /New writing/);
async function typeIn(selector, value) {
  const input = document.querySelector(selector);
  input.value = value;
  input.dispatchEvent(new window.Event("input", { bubbles: true }));
  await settle();
}
assert.equal(window.getComputedStyle(document.querySelector("#git-commit-message")).borderRadius, "6px");
assert.equal(window.getComputedStyle(document.querySelector(".git-change-list input")).width, "16px");
await typeIn("#git-commit-message", "Coast draft");
await new Promise((resolve) => setTimeout(resolve, 230));
await settle();
assert.match(document.body.textContent, /Missing attachment map.png/);
assert.ok(
  [...document.querySelectorAll("button")].find((button) => button.textContent.trim() === "Create snapshot").disabled,
);
document.querySelector(".selection-note input").click();
await settle();
rejectSubset = false;
await click("Create snapshot");
assert.deepEqual(errors, ["Files changed since review"]);
assert.equal(document.querySelector("#git-commit-message").value, "Coast draft");
assert.equal(document.querySelectorAll(".git-change-list input")[1].checked, false);
await new Promise((resolve) => setTimeout(resolve, 210));
await settle();
assert.match(document.body.textContent, /No missing dependencies found/);
await click("Create snapshot");
assert.match(document.body.textContent, /Git could not sign.*gpg.program/);
assert.deepEqual(errors, ["Files changed since review"]);
assert.equal(document.querySelector("#git-commit-message").value, "Coast draft");
await new Promise((resolve) => setTimeout(resolve, 210));
await settle();
await click("Create snapshot");
assert.doesNotMatch(document.body.textContent, /Git could not sign/);
assert.deepEqual(selected, [
  ["Coast draft", [path], "preview-0"],
  ["Coast draft", [path], "preview-1"],
  ["Coast draft", [path], "preview-2"],
]);
assert.match(document.body.textContent, /Saved “Coast draft” locally/);
await typeIn(".history-search", "flood");
await click("Load older snapshots");
assert.deepEqual(historyCalls.at(-1), [history[0].hash, 50]);
assert.equal(document.querySelectorAll(".git-history-toggle").length, 1);
document.querySelector(".git-history-toggle").click();
await settle();
assert.match(document.body.textContent, /Missing linked entry in Old town/);
await click("Review changes");
assert.match(document.querySelector(".git-snapshot-dialog").textContent, /Original coast/);
assert.match(document.querySelector(".git-snapshot-dialog").textContent, /Deleted text/);
document.querySelector("#git-snapshot-close").click();
await settle();
await click("Open read-only");
assert.match(document.querySelector("dialog").textContent, /Historic world/);
await typeIn("dialog input", "pools");
assert.equal(document.querySelectorAll("dialog nav button").length, 2);
await click("Original coast");
checkReaderButtons();
assert.equal(document.querySelector("dialog .prose img"), null);
assert.equal(document.querySelector("dialog svg image").getAttribute("href"), png);
assert.equal(document.querySelector("dialog svg image").getAttribute("x"), "100");
assert.equal(document.querySelector("dialog svg image").getAttribute("height"), "400");
assert.equal(document.querySelector("dialog .stored").open, false);
assert.equal(document.querySelector("dialog .stored summary").textContent, "View stored data");
assert.match(document.querySelector("dialog .stored").textContent, /sourceAssetId/);
assert.equal(document.querySelector("dialog svg circle[cx='500']").getAttribute("cy"), "120");
document.querySelector("dialog button[aria-label='Zoom in']").click();
await settle();
assert.equal(document.querySelector("dialog svg[aria-label='Historical map preview']").style.width, "200%");
document.querySelector("dialog .toolbar input").click();
await settle();
assert.equal(document.querySelector("dialog svg circle[cx='500']"), null);
assert.match(document.querySelector("dialog article").textContent, /Tide pools/);
await click("Old town");
assert.match(document.querySelector("dialog article").textContent, /North/);
await typeIn("dialog input", "");
await click("Island board");
checkReaderButtons();
const frames = document.querySelectorAll("dialog button.frame");
assert.equal(frames.length, 3);
assert.equal(frames[0].style.left, "0%");
assert.equal(frames[1].style.left, "50%");
assert.equal(frames[2].disabled, true);
assert.equal(frames[0].querySelector("svg image").getAttribute("href"), png);
assert.ok(frames[0].querySelector("svg path"));
assert.ok(frames[1].querySelector("svg circle"));
frames[0].click();
await settle();
const town = document.querySelector("dialog svg circle[cx='500']");
assert.equal(town.getAttribute("cy"), "380");
assert.equal(town.parentElement.getAttribute("fill"), "#128044");
assert.doesNotMatch(town.parentElement.getAttribute("stroke"), /url/);
assert.equal(document.querySelector("dialog svg text").textContent, "Town");
await click("Back to Island board");
assert.equal(document.querySelectorAll("dialog button.frame").length, 3);
assert.equal(mapReads.length, 0);
await click("Earlier Earth");
assert.equal(mapReads.length, 1);
assert.deepEqual(mapReads[0], {
  hash: history[50].hash,
  root: "/history",
  request: mapReads[0].request,
  map: "planet",
  asset: "terrain",
});
assert.equal(document.querySelector("dialog svg image").getAttribute("href"), png);
assert.equal(document.querySelector("dialog svg circle[cx='250']").getAttribute("cy"), "125");
assert.deepEqual(
  [...document.querySelectorAll("dialog .toolbar label")].map((label) => label.textContent.trim()),
  ["Ports"],
);
assert.match(document.querySelector("dialog .stored").textContent, /Currents/);
assert.equal(window.getComputedStyle(document.querySelector("dialog .toolbar label")).borderRadius, "8px");
assert.equal(window.getComputedStyle(document.querySelector("dialog .toolbar input")).width, "16px");
document.querySelector("dialog .toolbar input").click();
await settle();
assert.ok(!document.querySelector("dialog article svg circle"));
assert.ok(document.querySelector("dialog svg image"));
await click("Older world");
assert.match(document.querySelector("dialog article").textContent, /Terrain is unavailable/);
assert.equal(document.querySelector("dialog svg image"), null);
let finishTerrain;
lateTerrain = new Promise((resolve) => (finishTerrain = resolve));
await click("Earlier Earth");
await click("Old town");
assert.equal(cancelled, mapReads.at(-1).request);
finishTerrain(png);
await settle();
assert.equal(document.querySelector("dialog article svg"), null);
assert.match(document.querySelector("dialog article").textContent, /North/);
await click("Return to live project");
assert.equal(document.querySelector(".history-search").value, "flood");
assert.equal(document.querySelector("dialog"), null);
assert.equal(document.activeElement.textContent.trim(), "Open read-only");
let finishLate;
lateRead = new Promise((resolve) => (finishLate = resolve));
await click("Open read-only");
assert.match(document.querySelector("dialog").textContent, /Reading and validating/);
document.querySelector("dialog").dispatchEvent(new window.Event("cancel", { cancelable: true }));
await settle();
assert.ok(loadingRequest);
assert.equal(cancelled, loadingRequest);
finishLate({});
await settle();
assert.equal(document.querySelector("dialog"), null);
lateRead = null;
failRead = true;
await click("Open read-only");
assert.match(document.querySelector("dialog").textContent, /Missing asset/);
await click("Return to live project");
assert.match(document.body.textContent, /Project preview unavailable/);
document.querySelector(".git-history-toggle").click();
await settle();
project.gitInspectSnapshot = async () => {
  throw new Error("Missing attachment map.png");
};
document.querySelector(".git-history-toggle").click();
await settle();
assert.match(document.body.textContent, /Missing attachment map.png/);
assert.ok(
  [...document.querySelectorAll("button")].find((button) => button.textContent.trim() === "Open read-only").disabled,
);
await click("Review changes");
assert.match(document.querySelector(".git-snapshot-dialog").textContent, /Deleted text/);
document.querySelector("#git-snapshot-close").click();
await settle();

// Opening the panel and editing local Git configuration must be offline.
const transfers = [];
const destination = {
  name: "origin",
  fetchUrl: "https://example.org/reading.git",
  pushUrl: "git@example.org:backup.git",
  separatePushUrl: true,
  blockedReason: null,
};
const reviewed = {
  projectRoot: "/history",
  remote: destination,
  branch: "main",
  head: history[0].hash,
  recovery: null,
};
let savedRemote = null;
Object.assign(project, {
  gitRemoteList: async () => (savedRemote ? [savedRemote] : []),
  gitRemoteAdd: async (name, url) => {
    assert.equal(name, "origin");
    assert.equal(url, destination.fetchUrl);
    savedRemote = destination;
    return [savedRemote];
  },
  gitCheckDestination: async (target) => {
    transfers.push(["check", target]);
    return "empty";
  },
  gitPush: async (target, force) => {
    transfers.push(["push", target, force]);
    return project.gitStatus();
  },
});
document.querySelector(".git-repository-block .git-section-toggle").click();
await settle();
setDisplayLanguage("ja");
await settle();
if (process.env.DAENA_CHECK_TRANSLATIONS) {
  const repository = document.querySelector(".git-repository-block");
  assert.match(repository.textContent, /履歴をまとめる…/);
  assert.match(repository.textContent, /ローカルの過去のスナップショットは完全に削除されます/);
}
setDisplayLanguage("en");
await settle();
await click("Connect repository");
assert.match(document.body.textContent, /system Git for sign-in/);
await typeIn("#git-remote-url", destination.fetchUrl);
await click("Save destination");
assert.match(document.body.textContent, /Visibility unknown/);
assert.match(document.body.textContent, /private repository/);
await click("Edit URL");
assert.match(document.body.textContent, /only the fetch address/);
await click("Cancel");
await click("Refresh");
await click("Check destination…");
assert.equal(document.activeElement.id, "git-confirm-cancel");
await click("Cancel");
await click("Push…");
const review = document.querySelector('[role="alertdialog"]');
assert.ok(review.textContent.includes(destination.pushUrl));
assert.ok(review.textContent.includes(destination.fetchUrl));
assert.match(review.textContent, /origin · main/);
assert.match(review.textContent, /deleted text/);
assert.match(review.textContent, /Project preview unavailable/);
assert.match(review.textContent, /Missing attachment map.png/);
await click("Cancel");
assert.deepEqual(transfers, []);
await click("Check destination…");
await click("Check destination");
assert.match(document.body.textContent, /appears empty/);
assert.deepEqual(transfers, [["check", reviewed]]);
let finishInspection;
project.gitInspectSnapshot = async (root, _id, hash, paths) => {
  assert.equal(root, reviewed.projectRoot);
  assert.equal(hash, reviewed.head);
  assert.deepEqual(paths, []);
  return new Promise((resolve) => (finishInspection = resolve));
};
await click("Push…");
const pushReview = document.querySelector('[role="alertdialog"]');
assert.ok(pushReview.querySelector(".primary-button").disabled);
finishInspection(["Missing linked entry in Old town"]);
await settle();
assert.match(pushReview.textContent, /Incomplete snapshot/);
assert.match(pushReview.textContent, /Missing linked entry in Old town/);
await click("Push snapshots");
assert.deepEqual(transfers, [
  ["check", reviewed],
  ["push", reviewed, false],
]);
assert.match(document.body.textContent, /successful push/);
// Cancelling an active check is distinct from dismissing the review. A
// late success from the transport must not replace the cancellation notice.
let checkRequest;
let completeCheck;
let cancellationId;
project.gitCheckDestination = async (target, id) => {
  assert.deepEqual(target, reviewed);
  checkRequest = id;
  return new Promise((resolve) => (completeCheck = resolve));
};
project.gitCancelSnapshot = async (id) => {
  cancellationId = id;
};
await click("Check destination…");
await click("Check destination");
assert.ok(checkRequest);
assert.match(document.querySelector('[role="alertdialog"]').textContent, /one minute/);
await click("Cancel check");
assert.equal(cancellationId, checkRequest);
completeCheck("sameTip");
await settle();
assert.match(document.body.textContent, /Destination check cancelled/);
assert.doesNotMatch(document.body.textContent, /points to the latest local snapshot/);
project.gitCheckDestination = async () => {
  throw new Error("Git sign-in was cancelled.");
};
await click("Check destination…");
await click("Check destination");
assert.match(document.body.textContent, /Git sign-in was cancelled/);
project.gitCheckDestination = async () => "sameTip";
await click("Check destination…");
await click("Check destination");
assert.match(document.body.textContent, /points to the latest local snapshot/);
// Backup needs a usable local preview and independent confirmation of
// the reviewed commit. A plain push or a failed retry cannot create a receipt.
assert.doesNotMatch(document.body.textContent, /Last confirmed backup/);
await click("Back up now…");
finishInspection(["Missing entry"]);
await settle();
const backupReview = document.querySelector('[role="alertdialog"]');
assert.ok(backupReview.querySelector(".primary-button").disabled);
assert.match(backupReview.textContent, /complete follow-up/);
await click("Cancel");
let backups = 0;
let stopBackup;
let backupRequest;
project.gitInspectSnapshot = async () => [];
project.gitBackupNow = async (target, id) => {
  assert.deepEqual(target, reviewed);
  assert.ok(id);
  backups++;
  backupRequest = id;
  return new Promise((resolve) => (stopBackup = resolve));
};
await click("Back up now…");
assert.equal(backups, 0);
await click("Back up now");
await click("Stop backup");
assert.equal(cancellationId, backupRequest);
stopBackup(reviewed.head);
await settle();
assert.match(document.body.textContent, /may have received/);
assert.doesNotMatch(document.body.textContent, /Last confirmed backup/);
project.gitBackupNow = async () => "wrong-head";
await click("Back up now…");
await click("Back up now");
assert.match(document.body.textContent, /Backup unconfirmed/);
assert.doesNotMatch(document.body.textContent, /Last confirmed backup/);
assert.ok(document.querySelector(".auto-backup input").disabled);
project.gitBackupNow = async (target) => {
  device.receipts = [{ remote: target.remote, branch: target.branch, hash: target.head, confirmedAt: Date.now() }];
  return target.head;
};
await click("Back up now…");
await click("Back up now");
assert.match(document.body.textContent, /Last confirmed backup/);
assert.ok(document.querySelector(".git-remote-list code").title === reviewed.head);
project.gitBackupNow = async () => {
  throw new Error("Network offline");
};
await click("Back up now…");
await click("Back up now");
assert.match(document.body.textContent, /Network offline/);
assert.match(document.body.textContent, /Last confirmed backup/);
console.log("Rendered verified backup, incomplete snapshot, stop and retry passed");
let automaticCalls = 0;
let currentView;
const unsubscribe = backupView.subscribe((view) => (currentView = view));
project.gitSetAutomaticBackup = async (root, target) => {
  assert.equal(root, "/history");
  if (target) assert.deepEqual(target, reviewed);
  device.automatic = target ? { target, pending: [], retryAt: null, error: null } : null;
  return structuredClone(device);
};
project.gitRunPendingBackup = async (root, id) => {
  assert.ok(id);
  assert.equal(root, "/history");
  automaticCalls++;
  device.automatic.error = "Offline";
  device.automatic.retryAt = Date.now() + 60_000;
  return structuredClone(device);
};
document.querySelector(".auto-backup input").click();
await settle();
assert.match(document.querySelector('[role="alertdialog"]').textContent, /does not pull/);
await click("Cancel");
assert.equal(device.automatic, null);
document.querySelector(".auto-backup input").click();
await settle();
await click("Enable automatic backup");
assert.ok(device.automatic);
assert.equal(automaticCalls, 0);
device.automatic.pending = ["pending"];
device.automatic.retryAt = Date.now();
await refreshBackup("/history");
await new Promise((resolve) => setTimeout(resolve, 30));
await settle();
assert.equal(automaticCalls, 1);
assert.match(document.body.textContent, /Next retry/);
assert.match(backupSummary(currentView).detail, /1 snapshot pending/);
assert.equal(backupSummary(currentView).needsAttention, true);
assert.match(backupSummary(currentView).detail, /confirmed/);
await click("Turn off automatic backup");
assert.equal(device.automatic, null);
stopMonitoring();
stopMonitoring = monitorBackup("/history");
await settle();
assert.equal(automaticCalls, 1);
assert.match(document.body.textContent, /Last confirmed backup/);
assert.equal(backupSummary(currentView).needsAttention, false);
unsubscribe();
console.log("Rendered separate consent, background upload, status, opt-out and reopened confirmation passed");
project.gitStatus = async () => ({ repository: true, branch: "", unmerged_paths: [] });
await click("Refresh");
assert.match(document.body.textContent, /Switch to a local branch/);
assert.doesNotMatch(document.body.textContent, /Last confirmed backup/);
assert.ok([...document.querySelectorAll(".git-remote-actions button")].slice(0, 3).every((button) => button.disabled));
assert.equal(transfers.length, 2);
console.log("Rendered offline setup, split URLs, cancellation, manual destination check and reviewed push passed");
await unmount(app);
stopMonitoring();
project.gitToolInfo = async () => ({ available: false, error: "Git missing" });
const missingGit = mount(Panel, {
  target: document.body,
  props: { projectOpen: true, projectId: "/history", onError: (err) => errors.push(err) },
});
await settle();
assert.match(document.body.textContent, /Git not available/);
assert.equal(document.querySelector(".git-remote-actions"), null);
assert.equal(transfers.length, 2);
await unmount(missingGit);
await window.happyDOM.close();
console.log("Rendered selection, stale retry, pinned history, deletion, isolated reading and return passed");
