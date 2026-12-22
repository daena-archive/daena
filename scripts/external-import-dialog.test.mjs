import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { emit } from "@tauri-apps/api/event";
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
const { mount, unmount, flushSync, ExternalImportDialog, setDisplayLanguage } = await import(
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
const documents = [
  item,
  ...Array.from({ length: 55 }, (_, index) => ({
    ...item,
    id: "doc" + (index + 1),
    title: "Chapter " + (index + 1),
    source_path: "Book/" + (index + 1) + ".md",
  })),
];
documents[2].links = [{ kind: "internal", resolution: "resolved", target: "Book/1.md", resolved_object_id: "doc1" }];
const items = [
  ...documents.map((value) => ({ kind: "object", value })),
  { kind: "asset", value: { filename: "Map.png", source_path: "Images/Map.png", owner_object_id: "doc55", size: 500 } },
];
const review = {
  duplicates: { doc55: ["match"], doc53: ["other"] },
  tags: { doc55: ["finale"] },
  assets: ["Images/Map.png"],
  unsupported: [],
  unresolved: ["doc54"],
  diagnosticOffsets: [51],
};
const previews = [];
const plans = [];
const commits = [];
let cancelled = 0;
const validation = {
  validationId: "create-A",
  createCount: 1,
  mapCount: 0,
  skipCount: 0,
  assetCount: 0,
  reusedAssetCount: 0,
  relationshipCount: 0,
  warningCount: 0,
  errorCount: 0,
  issues: [],
};
const calls = [];
let finishValidation;
let finishPreview;
let queueAnalysis = false;
let delayPreview = false;
const queued = {
  sessionId: "queued-session",
  sequence: 0,
  state: "queued",
  processedEntries: 0,
  stagedObjectCount: 0,
  unsupportedCount: 0,
  sourceBytes: 0,
};
mockIPC(
  (cmd, args) => {
    switch (cmd) {
      case "project_external_importers":
        return [
          {
            id: "generic",
            name: "Documents",
            description: "Markdown and text",
            extensions: ["md", "txt"],
            sourceKinds: ["folder", "file"],
          },
        ];
      case "project_external_import_select_source":
        return { displayName: "Notes", sourceHandle: "source" };
      case "project_external_import_analyze_begin":
        if (queueAnalysis) return queued;
        return {
          sequence: 1,
          sessionId: "session",
          state: "ready",
          result: {
            summary: {
              document_count: documents.length,
              link_count: 2,
              unresolved_link_count: 1,
              asset_count: 1,
              folder_count: 0,
              warning_count: 0,
              error_count: 0,
              unsupported_count: 0,
            },
          },
        };
      case "project_external_import_analysis_page":
        previews.push(args);
        if (delayPreview)
          return new Promise((resolve) => {
            finishPreview = () => resolve({ totalItems: items.length, items: [items[args.offset]] });
          });
        return { totalItems: items.length, items: items.slice(args.offset, args.offset + args.limit) };
      case "project_external_import_candidate_plan":
        plans.push(JSON.parse(JSON.stringify(args.input)));
        return {
          planId: "sha256:plan",
          review: args.input.includeReview ? review : undefined,
          diagnostics: [],
          issues: [],
          objects: documents.map((doc) => ({
            stagedObjectId: doc.id,
            title: doc.title,
            sourcePath: doc.source_path,
            mapping: {
              entityType:
                args.input.mappings.items?.[doc.id]?.entityType ?? args.input.mappings.global?.entityType ?? null,
            },
          })),
        };
      case "project_external_import_analysis_cancel":
        cancelled++;
        return { sessionId: args.sessionId, sequence: 3, state: "cancelled" };
      case "project_external_import_commit":
        commits.push(args.input);
        return {
          source: { display_name: "Notes" },
          importer: { name: "Documents" },
          requestId: "request",
          created: [],
          mapped: [{ sourcePath: "Book/55.md", entityId: "match" }],
          skippedSourcePaths: ["A.md"],
          decisions: [],
          assets: [],
          reusedAssetCount: 1,
          fields: [],
          relationships: [],
          unsupported: [],
          missingReferences: [],
          diagnostics: [],
          warnings: [{ code: "warning", message: "One attachment skipped" }],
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
      schemas: [
        {
          entityTypes: [{ id: "note", name: "Note" }],
          fields: [
            {
              key: "links",
              label: "Links to",
              type: "relationship",
              relationshipType: "links",
              entityTypes: ["note"],
              targetEntityTypes: ["note"],
            },
            {
              key: "visits",
              label: "Visits",
              type: "relationship",
              relationshipType: "visits",
              entityTypes: ["note"],
              targetEntityTypes: ["place"],
            },
          ],
        },
      ],
      templates: [],
    },
  ],
  entities: [
    { id: "other", name: "Other", entity_type: "note", revision: "r1" },
    { id: "match", name: "Matching note", entity_type: "note", revision: "r2" },
  ],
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
function search(selector, value) {
  const input = document.querySelector(selector);
  input.value = value;
  flushSync(() => input.dispatchEvent(new window.Event("input", { bubbles: true })));
}
try {
  await settle();
  button("Choose folder").click();
  await settle();
  assert.deepEqual(
    previews.map((p) => [p.offset, p.limit]),
    [[0, 1]],
    "load only the selected source body",
  );
  assert.match(document.querySelector(".source-stats").textContent, /0 folders ·\s+0 warnings ·\s+0 errors/);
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
  finishValidation({
    ...validation,
    createCount: 0,
    skipCount: 1,
    assetCount: 1,
    relationshipCount: 2,
    validationId: "skip-A",
  });
  await settle();
  assert.match(
    document.querySelector(".validation-panel").textContent,
    /1 attachment ·\s+2 relationships ·\s+0 warnings/,
  );
  if (process.env.DAENA_CHECK_TRANSLATIONS) {
    flushSync(() => setDisplayLanguage("ja"));
    assert.match(document.querySelector(".validation-panel").textContent, /添付ファイル 1件 ·\s+関連 2件 ·\s+警告0件/);
    flushSync(() => setDisplayLanguage("en"));
    assert.match(
      document.querySelector(".validation-panel").textContent,
      /1 attachment ·\s+2 relationships ·\s+0 warnings/,
    );
  }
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
  assert.match(document.querySelector(".commit-confirmation").textContent, /I reviewed and accept the 1 warning\./);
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
  button("Back to mapping").click();
  await settle();
  const searchBox = 'input[aria-label="Search staged items"]';
  const filter = 'select[aria-label="Filter staged items"]';
  const bulk = 'select[aria-label="Bulk action"]';
  const rowButtons = () => [...document.querySelectorAll(".row button")];
  choose(filter, "diagnostic");
  assert.equal(rowButtons().length, 1);
  assert.match(rowButtons()[0].textContent, /Chapter 51/);
  choose(filter, "all");
  search(searchBox, "FINALE");
  assert.equal(rowButtons().length, 1);
  rowButtons()[0].click();
  await settle();
  assert.equal(previews.at(-1).offset, 55);
  assert.match(document.querySelector(".match").textContent, /Matching note/);
  choose(".decision-card select", "map_to_existing");
  assert.equal(button("Validate plan").disabled, true, "mapping requires a deliberate choice");
  assert.match(document.querySelector(".decision-card").textContent, /source text will not be imported/);
  choose(filter, "missingTarget");
  assert.equal(rowButtons().length, 1);
  assert.match(rowButtons()[0].textContent, /Select a target/);
  button("Map to this entity").click();
  await settle();
  assert.equal(button("Validate plan").disabled, false);
  search(searchBox, "");
  choose(filter, "duplicate");
  assert.equal(rowButtons().length, 1);
  assert.match(rowButtons()[0].textContent, /Chapter 53/);
  document.querySelector(".select-line input").click();
  await settle();
  choose(bulk, "skip");
  button("Apply").click();
  await settle();
  assert.equal(rowButtons().length, 0);
  choose(filter, "all");
  search(searchBox, "book/");
  document.querySelector(".select-line input").click();
  await settle();
  choose(bulk, "type:note");
  button("Apply").click();
  await new Promise((resolve) => setTimeout(resolve, 250));
  assert.equal(Object.keys(plans.at(-1).mappings.items).length, 55);
  assert.equal(plans.at(-1).includeReview, false);
  assert.equal(plans.at(-1).mappings.items.a, undefined);
  search(searchBox, "Map.png");
  rowButtons()[0].click();
  await settle();
  assert.equal(previews.at(-1).offset, 56);
  assert.match(document.querySelector(".item-inspector").textContent, /Book\/55.md/);
  button("Validate plan").click();
  await settle();
  assert.deepEqual(calls.at(-1), {
    doc53: { kind: "skip" },
    doc55: { kind: "map_to_existing", entity_id: "match", expected_revision: "r2" },
  });
  finishValidation({
    ...validation,
    validationId: null,
    errorCount: 1,
    issues: [
      { code: "field", severity: "error", message: "Check the field", objectId: "doc54", sourcePath: "Book/54.md" },
    ],
  });
  await settle();
  assert.match(document.querySelector(".validation-panel").textContent, /1 blocking issue\b/);
  button("Book/54.md").click();
  await settle();
  assert.equal(previews.at(-1).offset, 54);
  assert.equal(document.querySelector(searchBox).value, "");
  assert.match(document.querySelector(".row.active").textContent, /Chapter 54/);
  assert.equal(commits.length, 0);
  button("Validate plan").click();
  await settle();
  finishValidation({ ...validation, reusedAssetCount: 1, validationId: "last-plan" });
  await settle();
  button("Review commit").click();
  await settle();
  assert.match(document.querySelector(".validation-panel").textContent, /0 attachments added · 1 reused/);
  button("Commit import").click();
  await settle();
  assert.match(
    document.querySelector('section[aria-label="Import report"]').textContent,
    /0 attachments added · 1 reused/,
  );
  assert.equal(commits.length, 1);
  assert.equal(commits[0].validationId, "last-plan");
  choose('select[aria-label="Report category"]', "Mapped");
  assert.match(document.querySelector(".results").textContent, /Matching note/);
  search('input[aria-label="Search report"]', "A.md");
  assert.equal(document.querySelector(".results").textContent.trim(), "No matching results");
  button("Import another source").click();
  await settle();
  assert.equal(cancelled, 0, "never cancel a committed session");
  assert.ok(button("Choose folder"));

  queueAnalysis = true;
  button("Choose folder").click();
  await settle();
  assert.match(document.body.textContent, /Waiting to start/);
  const progress = { ...queued, sequence: 2, state: "analyzing", processedEntries: 15, currentSourcePath: "Live.md" };
  await emit("external-import-progress", progress);
  await emit("external-import-progress", { ...progress, sequence: 1, currentSourcePath: "Old.md" });
  await settle();
  assert.equal(document.querySelector(".current-path").textContent, "Live.md");
  button("Cancel analysis").click();
  await settle();
  await emit("external-import-progress", { ...progress, sequence: 4, state: "ready" });
  await settle();
  assert.equal(cancelled, 1);
  assert.match(document.body.textContent, /Analysis cancelled/);
  button("Choose another source").click();
  await settle();
  queueAnalysis = false;
  button("Choose folder").click();
  await settle();
  assert.deepEqual(plans.at(-1).mappings.items, {});
  delayPreview = true;
  rowButtons()[1].click();
  await settle();
  delayPreview = false;
  rowButtons()[2].click();
  await settle();
  finishPreview();
  await settle();
  assert.equal(document.querySelector(".item-inspector h3").textContent, "Chapter 2");
  choose(".mapping-card select", "note");
  await new Promise((resolve) => setTimeout(resolve, 250));
  const links = () => document.querySelector(".mapping-fields select");
  assert.deepEqual(
    [...links().options].map((option) => option.value),
    ["", "links"],
  );
  rowButtons()[1].click();
  await settle();
  choose(".decision-card select", "skip");
  rowButtons()[2].click();
  await settle();
  assert.equal(links().disabled, true, "skipped targets do not become relationships");
  document.querySelector('button[aria-label="Next page"]').click();
  await settle();
  button("Show current item").click();
  await settle();
  assert.match(document.querySelector(".row.active").textContent, /Chapter 2/);
  button("Start over").click();
  await settle();
  assert.equal(cancelled, 2);
  assert.equal(commits.length, 1);
  assert.ok(button("Choose folder"));
} finally {
  await unmount(app);
  clearMocks();
  await window.happyDOM.close();
}
console.log("external import dialog checks passed");
