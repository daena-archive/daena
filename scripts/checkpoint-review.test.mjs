import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { checkReviewActions, loadControlStyles } from "./control-styles.mjs";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/checkpoint-review");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: {
      entry: resolve(root, "scripts/checkpoint-review-entry.ts"),
      formats: ["es"],
      fileName: () => "dialog.js",
      cssFileName: "dialog",
    },
  },
});
const window = new Window();
const { document } = window;
await loadControlStyles(document, resolve(outDir, "dialog.css"));
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const {
  mount,
  unmount,
  flushSync,
  CheckpointReviewDialog,
  SchemaImpactReview,
  ProjectCenter,
  dialogState,
  resolveDialog,
} = await import(pathToFileURL(resolve(outDir, "dialog.js")).href);

const choices = [];
const review = {
  differences: [{ path: "entities/test/document.md", local: "My pending draft", external: "<b>External</b>" }],
  localError: null,
  externalError: null,
  token: "preview",
};
function render(data) {
  const app = mount(CheckpointReviewDialog, {
    target: document.body,
    props: { review: data, choose: (choice) => choices.push(choice) },
  });
  flushSync();
  return app;
}
function button(name) {
  const el = [...document.querySelectorAll("button")].find((el) => el.textContent.trim() === name);
  assert.ok(el, name);
  return el;
}
function click(name) {
  button(name).click();
  flushSync();
}
for (const [label, choice] of [
  ["Keep local", "local"],
  ["Use portable files", "external"],
]) {
  const app = render(review);
  button(label).focus();
  assert.equal(window.getComputedStyle(button(label)).outlineStyle, "solid");
  checkReviewActions(document, "Cancel", "Use portable files", "Keep local");
  assert.match(document.body.textContent, /My pending draft/);
  assert.equal(document.querySelector("pre b"), null);
  assert.match(document.body.textContent, /<b>External<\/b>/);
  click(label);
  checkReviewActions(document, "Back", "Save both and apply");
  click("Back");
  assert.equal(choices.length, 0);
  click(label);
  click("Save both and apply");
  assert.deepEqual(choices.splice(0), [choice]);
  await unmount(app);
}
const match = render({ ...review, differences: [] });
assert.equal(document.querySelector("h2").textContent, "Files match");
assert.doesNotMatch(document.body.textContent, /Keep local|Choose one version/);
assert.match(document.body.textContent, /back up both copies/);
click("Back up and refresh files");
assert.deepEqual(choices.splice(0), ["local"]);
await unmount(match);
const unavailable = render({ ...review, differences: [], localError: "Invalid file" });
assert.doesNotMatch(document.body.textContent, /Files match|Back up and refresh files/);
assert.ok(button("Keep local").disabled);
await unmount(unavailable);

const blocked = render({ ...review, externalError: "Missing asset" });
assert.equal(button("Use portable files").disabled, true);
checkReviewActions(document, "Use portable files");
click("Cancel");
assert.deepEqual(choices, [null]);
await unmount(blocked);
console.log("Checkpoint review choices, confirmation, cancellation and invalid external files passed");

for (const ok of [true, false]) {
  const preview = {
    ok,
    changeKind: "additive",
    unresolvedTypeRemovals: [],
    errors: [],
    warnings: [],
    affectedTypes: [],
    affectedFields: [],
    affectedTemplates: [],
    compatibilityNotes: [],
  };
  const app = mount(SchemaImpactReview, {
    target: document.body,
    props: { preview, onCancel: () => {}, onConfirm: () => {} },
  });
  flushSync();
  assert.equal(button("Confirm save").disabled, !ok);
  checkReviewActions(document, "Cancel", "Confirm save");
  await unmount(app);
}

const clean = { state: "clean", dirty_count: 0 };
const history = { repository: true, head: "a123456789abc", branch: "main", canonical_changes: [], unmerged_paths: [] };
for (const [sync, gitStatus, expected, detail] of [
  [clean, { ...history, repository: false }, "Checkpoint current", "Set up Snapshots"],
  [clean, history, "Checkpoint current", "Latest snapshot · a123456789"],
  [clean, null, "Checkpoint current", "Could not check history"],
  [
    { state: "pending", dirty_count: 2 },
    { ...history, unmerged_paths: ["a"] },
    "2 portable changes pending",
    "1 snapshot conflict",
  ],
  [{ state: "failed", export_error: "Disk full" }, { ...history, head: null }, "Disk full", "No local snapshots yet."],
]) {
  const center = mount(ProjectCenter, {
    target: document.body,
    props: { summary: { name: "Test", root: "/project", sync }, gitStatus, archivedCount: 3 },
  });
  flushSync();
  const rows = document.querySelectorAll(".status-row");
  assert.ok(rows[0].textContent.includes(expected), rows[0].textContent);
  assert.ok(rows[1].textContent.includes(detail), rows[1].textContent);
  assert.ok([...document.querySelectorAll(".nav-count")].some((count) => count.textContent === "3"));
  rows[0].querySelector("button").click();
  flushSync();
  assert.ok(document.body.textContent.includes("Create recovery backup"));
  await unmount(center);
}

for (const outcome of ["cancelled", "failed", "restored"]) {
  const center = mount(ProjectCenter, {
    target: document.body,
    props: {
      section: "data",
      summary: { name: "Test", root: "/project", sync: { state: "clean" } },
      onRecoveryBackup: async () => "/copies/safe",
      onRestoreRecoveryCopy: async (path) => {
        assert.equal(path, "/copies/safe");
        if (outcome === "failed") throw new Error("Corrupt backup");
        return "/recovered/project";
      },
      onRestoreRecoveryBackup: async (path) => {
        assert.equal(path, "/copies/safe");
        if (outcome === "failed") throw new Error("Missing asset");
        return outcome === "restored";
      },
    },
  });
  flushSync();
  click("Create recovery backup");
  await new Promise((resolve) => setImmediate(resolve));
  flushSync();
  click("Restore as separate project");
  await new Promise((resolve) => setImmediate(resolve));
  flushSync();
  assert.equal(document.body.textContent.includes("Corrupt backup"), outcome === "failed");
  assert.equal(document.body.textContent.includes("/recovered/project"), outcome !== "failed");
  click("Restore recovery backup");
  assert.match(dialogState.current.message, /archive.*portable files/);
  resolveDialog(true);
  await new Promise((resolve) => setImmediate(resolve));
  flushSync();
  assert.equal(document.body.textContent.includes("Recovery backup restored."), outcome === "restored");
  assert.equal(document.body.textContent.includes("Missing asset"), outcome === "failed");
  await unmount(center);
}
console.log("Recovery confirmation and outcome feedback passed");
