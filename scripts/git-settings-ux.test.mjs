import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const source = await readFile(new URL("../src/lib/GitSettingsPanel.svelte", import.meta.url), "utf8");

const createSnapshot = source.indexOf("<h3>Create snapshot</h3>");
const snapshotHistory = source.indexOf("<h3>Snapshot history</h3>");
const repositoryTools = source.indexOf("<strong>Sync & repository</strong>");

assert.ok(createSnapshot >= 0, "the primary Create snapshot workflow is present");
assert.ok(snapshotHistory > createSnapshot, "snapshot history follows snapshot creation");
assert.ok(repositoryTools > snapshotHistory, "sync and repository tools remain secondary to history");

assert.match(source, /aria-expanded=\{changesExpanded\}/, "the change selection can collapse");
assert.match(source, /aria-expanded=\{messageExpanded\}/, "the snapshot message editor can collapse");
assert.match(source, /commitMessageTitle \|\| "Add a message"/, "a collapsed message keeps its title visible");
assert.match(source, /snapshotBlockReason/, "the primary action exposes a concrete block reason");
assert.match(source, /Suggest message/, "deterministic message suggestions remain available");
assert.match(source, /Write with AI/, "the optional AI action has an explicit label");

assert.match(source, /toggleHistoryMessage\(entry\.hash\)/, "history rows expand on demand");
assert.match(source, /Review changes/, "expanded history exposes snapshot review");
assert.match(source, /Restore this snapshot…/, "restore remains explicit and destructive");
assert.match(source, /await selectSnapshotChange\(firstChangedPath\)/, "snapshot review selects the first change");
assert.match(source, /<summary>Technical details<\/summary>/, "commit hashes stay behind a disclosure");
assert.match(source, /<summary>Show stored path<\/summary>/, "stored file paths stay behind a disclosure");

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
    lib: { entry: resolve(root, "scripts/git-settings-entry.ts"), formats: ["es"], fileName: () => "panel.js" },
  },
});
const window = new Window();
const { document } = window;
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, flushSync, Panel, project } = await import(pathToFileURL(resolve(outDir, "panel.js")).href);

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
await click("Compare");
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
          { id: "town", name: "Old town" },
        ],
        documents: [{ entity_id: "coast", body: "<img src=x> Tide pools and [[]](town)" }],
        fields: [
          { entity_id: "town", key: "Harbor", namespace: "town", value: "North" },
          {
            entity_id: "coast",
            namespace: "maps",
            key: "map",
            value: {
              schemaVersion: 1,
              provider: { id: "daena-openlayers" },
              sourceAssetId: "source",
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
        assets: [],
        module_records: [],
      },
      images: {},
      maps: {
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
const app = mount(Panel, {
  target: document.body,
  props: { projectOpen: true, projectId: "/history", onError: (e) => errors.push(e), beforeWrite: async () => true },
});
await settle();
await click("Enable snapshots");
assert.match(document.body.textContent, /No snapshots yet/);
assert.equal(document.querySelectorAll(".git-change-list input:checked").length, 2);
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
assert.deepEqual(selected, [
  ["Coast draft", [path], "preview-0"],
  ["Coast draft", [path], "preview-1"],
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
assert.equal(document.querySelector("dialog img"), null);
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
await unmount(app);
await window.happyDOM.close();
console.log("Rendered selection, stale retry, pinned history, deletion, isolated reading and return passed");
