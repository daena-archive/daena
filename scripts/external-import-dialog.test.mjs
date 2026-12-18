import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/external-import");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: { entry: resolve(root, "scripts/external-import-entry.ts"), formats: ["es"], fileName: () => "dialog.js" },
  },
});
const window = new Window();
const { document } = window;
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, flushSync, ExternalImportDialog } = await import(
  pathToFileURL(resolve(outDir, "dialog.js")).href
);
const item = {
  id: "a",
  source_path: "A.md",
  title: "A",
  body: { format: "markdown", body: "Text" },
  fields: {},
  links: [],
};
const validation = {
  validationId: "create-A",
  createCount: 1,
  mapCount: 0,
  skipCount: 0,
  assetCount: 0,
  relationshipCount: 0,
  warningCount: 0,
  errorCount: 0,
  issues: [],
};
const calls = [];
let finishValidation;
mockIPC(
  (cmd, args) => {
    switch (cmd) {
      case "project_external_importers":
        return [{ id: "generic", name: "Documents", sourceKinds: ["folder"] }];
      case "project_external_import_select_source":
        return { displayName: "Notes", sourceHandle: "source" };
      case "project_external_import_analyze_begin":
        return {
          sessionId: "session",
          state: "ready",
          result: {
            summary: {
              document_count: 1,
              asset_count: 0,
              folder_count: 0,
              warning_count: 0,
              error_count: 0,
              unsupported_count: 0,
            },
          },
        };
      case "project_external_import_analysis_page":
        return { totalItems: 1, items: [{ kind: "object", value: item }] };
      case "project_external_import_candidate_plan":
        return {
          planId: "sha256:plan",
          issues: [],
          objects: [{ stagedObjectId: "a", mapping: { entityType: "note" } }],
        };
      case "project_external_import_validate":
        calls.push(JSON.parse(JSON.stringify(args.input.decisions)));
        return new Promise((resolve) => {
          finishValidation = resolve;
        });
      default:
        throw new Error("Unexpected command " + cmd);
    }
  },
  { shouldMockEvents: true },
);

const props = {
  modules: [
    {
      id: "notes",
      name: "Notes",
      enabled: true,
      schemas: [{ entityTypes: [{ id: "note", name: "Note" }], fields: [] }],
      templates: [],
    },
  ],
  entities: [],
  onCommitted: async () => {},
  onClose: () => {},
};
const app = mount(ExternalImportDialog, { target: document.body, props });
const button = (label) => [...document.querySelectorAll("button")].find((el) => el.textContent.trim() === label);
const settle = async () => {
  await new Promise((resolve) => setImmediate(resolve));
  flushSync();
};
function choose(selector, value) {
  const select = document.querySelector(selector);
  select.value = value;
  flushSync(() => select.dispatchEvent(new window.Event("change", { bubbles: true })));
}
try {
  await settle();
  button("Choose folder").click();
  await settle();
  choose(".mapping-card select", "note");
  button("Validate plan").click();
  await settle();
  assert.deepEqual(calls[0], {});
  choose(".decision-card select", "skip");
  finishValidation(validation);
  await settle();
  assert.equal(button("Review commit"), undefined, "discard the response for the old decision");
  assert.equal(document.querySelector(".validation-panel"), null);

  button("Validate plan").click();
  await settle();
  assert.deepEqual(calls[1], { a: { kind: "skip" } });
  finishValidation({ ...validation, createCount: 0, skipCount: 1, validationId: "skip-A" });
  await settle();
  assert.ok(button("Review commit"));
  choose(".decision-card select", "");
  assert.ok(document.querySelector(".mapping-card"), "default action restores mapping");
  assert.equal(button("Review commit"), undefined);
  button("Validate plan").click();
  await settle();
  assert.deepEqual(calls[2], {}, "the default is distinct from explicitly creating a duplicate");
  finishValidation({ ...validation, warningCount: 1 });
  await settle();
  button("Review commit").click();
  await settle();
  document.querySelector(".commit-confirmation input").click();
  await settle();
  assert.equal(button("Commit import").disabled, false);
  button("Validate plan").click();
  await settle();
  assert.equal(button("Review commit"), undefined);
  finishValidation({ ...validation, warningCount: 1 });
  await settle();
  button("Review commit").click();
  await settle();
  assert.equal(button("Commit import").disabled, true, "acceptance belongs to one validation");
} finally {
  await unmount(app);
  clearMocks();
  await window.happyDOM.close();
}
console.log("external import dialog checks passed");
