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
  gitLog: async () => [{ hash: "abc1234", date: "2026-01-02", subject: "First snapshot" }],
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
await window.happyDOM.close();
console.log("Rendered snapshot conflict comparison, cancellation, portable review and merge passed");
