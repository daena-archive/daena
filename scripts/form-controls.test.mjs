import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { loadControlStyles } from "./control-styles.mjs";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/form-controls");
await build({
  root,
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: {
      entry: resolve(root, "scripts/form-controls-entry.ts"),
      formats: ["es"],
      fileName: () => "controls.js",
      cssFileName: "controls",
    },
  },
});
const window = new Window({ url: "http://localhost/" });
const { document } = window;
Object.assign(globalThis, { window, document });
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: window.localStorage });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const ui = await import(pathToFileURL(resolve(outDir, "controls.js")).href);
const noop = () => {};
const style = (el) => window.getComputedStyle(el);
async function render(component, props, check) {
  const target = document.body.appendChild(document.createElement("div"));
  const instance = ui.mount(component, { target, props });
  await new Promise((resolve) => setTimeout(resolve, 0));
  await ui.tick();
  await check(target);
  await ui.unmount(instance);
  target.remove();
}
function checkSearch(target) {
  const input = target.querySelector('input[type="text"]');
  input.focus();
  assert.equal(document.activeElement, input);
  assert.equal(style(input.parentElement).outlineStyle, "solid");
}
function checkBox(input) {
  const css = style(input);
  assert.equal(css.width, "16px");
  assert.equal(css.height, "16px");
  assert.equal(css.flexShrink, "0");
  const checked = input.checked;
  input.click();
  assert.equal(input.checked, !checked);
}
const styles = await loadControlStyles(document, resolve(outDir, "controls.css"));
await render(
  ui.SchemaFieldInput,
  {
    field: { key: "population", label: "Population", type: "number" },
    min: 0,
    idPrefix: "create",
  },
  async (target) => {
    const input = target.querySelector("#create-population");
    for (const value of ["-42", "0", "15", ""]) {
      input.value = value;
      input.dispatchEvent(new window.Event("input", { bubbles: true }));
      await ui.tick();
      assert.equal(input.validity.rangeUnderflow, value === "-42");
      assert.equal(input.getAttribute("aria-invalid"), String(value === "-42"));
    }
  },
);
const status = {
  visible: true,
  loading: false,
  loadError: "",
  validationError: { label: "Correct dates to save", message: "End date must be on or after the start date." },
  saving: false,
  saveError: "",
  dirty: true,
  savedAt: "",
  onRetryLoad: noop,
  onRetrySave: noop,
};
await render(ui.StatusSummary, status, (target) => {
  assert.match(target.querySelector('[role="status"]').textContent, /Correct dates to save/);
  assert.equal(target.querySelector("[title]").title, status.validationError.message);
  assert.equal(target.querySelector("button"), null);
});
await render(ui.StatusSummary, { ...status, validationError: null, saveError: "disk full" }, (target) => {
  assert.match(target.textContent, /Save paused/);
  assert.match(target.querySelector("button").textContent, /Retry now/);
});
await render(ui.DateEditor, { value: "2026", label: "Starts", onChange: noop, onClear: noop }, async (target) => {
  const [year, month, day] = target.querySelectorAll(".date-fields input");
  const edit = async (field, value) => {
    field.value = value;
    field.dispatchEvent(new window.Event("change", { bubbles: true }));
    await ui.tick();
  };
  await edit(month, "13");
  await edit(day, "40");
  assert.equal(month.value, "13");
  assert.equal(day.value, "40");
  assert.equal(year.validationMessage, "");
  assert.match(month.validationMessage, /month from 1 to 12/);
  await edit(month, "2");
  assert.equal(month.validationMessage, "");
  assert.match(day.validationMessage, /day from 1 to 28/);
  assert.equal(target.querySelector('[aria-invalid="true"]'), day);
  assert.equal(day.getAttribute("aria-describedby"), target.querySelector('[role="alert"]').id);
  await edit(day, "28");
  assert.equal(day.validationMessage, "");
});
await render(ui.CalendarPicker, { calendars: [], selectedId: "", onSelect: noop }, async (target) => {
  target.querySelector("button").click();
  await ui.tick();
  checkSearch(target);
});
await render(
  ui.InsertAssetDialog,
  {
    assets: { listAssets: async () => [], listSharedAssets: async () => [] },
    entityId: "test",
    open: true,
    onInsert: noop,
    onCancel: noop,
  },
  checkSearch,
);

const provider = { model: "", endpoint: "" };
await render(
  ui.ImageGenerationDialog,
  {
    projectId: "test",
    namespace: "lore",
    entity: { name: "Test" },
    contextChoices: [{ id: "item", label: "Name", value: "Test", defaultSelected: true }],
    imageProvider: provider,
    textProvider: provider,
    onAccepted: noop,
    onClose: noop,
  },
  async (target) => {
    checkBox(target.querySelector(".context-list input"));
    target.querySelector(".advanced-toggle").click();
    await ui.tick();
    const menus = target.querySelectorAll(".control-grid select");
    assert.equal(menus.length, 4);
    for (const menu of menus) assert.equal(style(menu).height, "32px");
  },
);
const metadataFields = [
  { key: "verified", label: "Verified", type: "boolean" },
  { key: "kind", label: "Kind", type: "enum", options: ["biological", "adoptive"] },
  { key: "customLabel", label: "Custom label", type: "text" },
  { key: "notes", label: "Notes", type: "text" },
];
await render(
  ui.FamilyRelationshipPanel,
  {
    context: { module: { schemas: [{ fields: [{ relationshipType: "parent", metadataFields }] }] } },
    relationship: { kind: "parent", type: "parent", parentKind: "biological", sourceId: "A", targetId: "B" },
    people: new Map(),
    onUpdated: noop,
    onDeleted: noop,
    onClose: noop,
  },
  (target) => {
    checkBox(target.querySelector(".check input"));
    for (const selector of ["select", "input:not([type])", "textarea"]) {
      const field = target.querySelector(selector);
      field.focus();
      assert.equal(style(field).outlineStyle, "solid", selector);
      assert.equal(style(field).borderRadius, "6px", selector);
      assert.equal(style(field).width, "100%", selector);
    }
  },
);
const query = async () => ({ items: [], hasMore: false, total: 0 });
await render(
  ui.TreeSurface,
  {
    context: { relationships: { query }, entities: { query }, modules: { list: async () => [] } },
    projectId: "test",
    restoreNonce: 1,
    initialRootId: "house",
    initialHouseName: "House",
    initialSession: { houseId: "house" },
    onOpenEntity: noop,
  },
  (target) => {
    const button = target.querySelector(".primary-button");
    assert.equal(button?.textContent.trim(), "Create person", target.textContent);
    assert.equal(style(button).borderRadius, "6px");
    assert.equal(style(button).padding, "8px 12px");
    assert.notEqual(style(button).backgroundColor, style(target.querySelector(".quiet-button")).backgroundColor);
  },
);
// Language runs in its own webview, with theme tokens but no shell controls.
styles.textContent = [
  await readFile(resolve(root, "packages/modules/language/src/plugin.css"), "utf8"),
  await readFile(resolve(outDir, "controls.css"), "utf8"),
].join("\n");
function checkExactInput(input) {
  for (const attribute of ["autocorrect", "autocapitalize", "autocomplete"])
    assert.equal(input.getAttribute(attribute), "off");
  assert.equal(input.getAttribute("spellcheck"), "false");
}
const languageProps = {
  active: true,
  selectedLanguage: { id: "language", name: "Test language" },
  registerLeaveGuard: noop,
  setMutationActive: noop,
};
await render(ui.Sounds, { ...languageProps, context: { records: { list: async () => [] } } }, async (target) => {
  target.querySelector(".language-mode-toggle").click();
  target.querySelector('[data-guide="language-add-sound"]').click();
  await ui.tick();
  for (const field of ["symbol", "ipa", "place", "manner", "voicing", "height", "backness", "rounding", "example"])
    checkExactInput(target.querySelector(`[name="${field}"]`));
  target.querySelector('button[type="submit"]').click();
  await ui.tick();
  const symbol = target.querySelector('[name="symbol"]');
  const helper = target.querySelector("small[role=alert]");
  assert.equal(helper.id, symbol.getAttribute("aria-describedby"));
  assert.equal(helper.textContent.trim(), "Symbol is required. IPA is optional.");
  assert.notEqual(style(helper).textTransform, "uppercase");
  assert.notEqual(style(helper).fontWeight, "700");
  assert.equal(symbol.getAttribute("aria-invalid"), "true");
  for (const value of ["  ", "p"]) {
    symbol.value = value;
    symbol.dispatchEvent(new window.Event("input", { bubbles: true }));
    await ui.tick();
    assert.equal(target.textContent.includes("Symbol is required"), !value.trim());
  }
  assert.equal(symbol.getAttribute("aria-invalid"), "false");
});
const paradigm = {
  name: "Nouns",
  slots: [{ id: "pl", label: "Plural" }],
  rules: [{ name: "Regular", operations: [{ slotId: "pl", op: "suffix", value: "s" }] }],
};
await render(
  ui.Forms,
  {
    ...languageProps,
    context: { records: { list: async (kind) => (kind === "paradigms" ? [{ id: "p", value: paradigm }] : []) } },
  },
  async (target) => {
    target.querySelector('[aria-label="Edit paradigm Nouns"]').click();
    await ui.tick();
    assert.equal(target.querySelector(".paradigm-preview"), null);
    assert.match(target.textContent, /Type a stem or choose a lexeme/);
    const stem = target.querySelector('[name="previewStem"]');
    stem.value = "zara";
    stem.dispatchEvent(new window.Event("input", { bubbles: true }));
    await ui.tick();
    assert.match(target.querySelector(".paradigm-preview").textContent, /zaras/);
  },
);
await render(
  ui.Lexicon,
  {
    context: {
      records: {
        list: async (kind, owner, { offset, limit }) => {
          if (kind !== "lexemes") return [];
          // The duplicate lives beyond the current filtered page and the first scan batch.
          if (limit === 100 && offset === 0)
            return Array.from({ length: 100 }, (_, i) => ({ id: String(i), value: { lemma: "other" } }));
          return [{ id: "word", value: { lemma: "sail", meanings: ["canvas"] } }];
        },
      },
    },
    ...languageProps,
    onPendingLexemeHandled: noop,
  },
  async (target) => {
    const picker = target.querySelector('[type="file"]');
    const input = [
      { lemma: "sail", meanings: ["canvas"] },
      { lemma: "sail", meanings: ["travel"] },
    ];
    Object.defineProperty(picker, "files", { value: [{ text: async () => JSON.stringify(input) }] });
    picker.dispatchEvent(new window.Event("change", { bubbles: true }));
    await new Promise((resolve) => setImmediate(resolve));
    assert.ok(ui.confirmState.message.includes("Row 1 (sail) will add an identical copy of a word."));
    assert.equal(ui.confirmState.confirmLabel, "Add including duplicates");
    ui.resolveConfirm(false);
    await ui.tick();
    input.shift();
    input.push(input[0]);
    picker.dispatchEvent(new window.Event("change", { bubbles: true }));
    await new Promise((resolve) => setImmediate(resolve));
    assert.ok(ui.confirmState.message.includes("Row 2 (sail) will add an identical copy of a word."));
    ui.resolveConfirm(false);
    await ui.tick();
    target.querySelector("details").open = true;
    checkBox(target.querySelector(".language-check input"));
    assert.equal(style(target.querySelector('[name="tagFilter"]')).width, "100%");
    target.querySelector('[data-guide="language-add-word"]').click();
    await ui.tick();
    for (const field of ["lemma", "sense-gloss-0"]) checkExactInput(target.querySelector(`[name="${field}"]`));
  },
);
for (const locked of [false, true]) {
  const draft = { systemId: "clauses.imperatives", config: { strategies: [], numberDistinction: true } };
  await render(ui.ClauseEditor, { draft, locked, lexemes: [] }, (target) => {
    const checks = target.querySelectorAll('[name="distinction"]');
    assert.equal(checks.length, 3);
    assert.equal(style(checks[0].parentElement).display, "inline-flex");
    assert.equal(checks[0].disabled, locked);
    checks[0].click();
    assert.equal(draft.config.numberDistinction, locked);
  });
  const value = { id: "custom", label: "Custom" };
  const pronouns = {
    systemId: "pronouns.personal",
    config: { axes: [{ id: "number", label: "Number", values: [value] }], cells: [] },
  };
  let prompted = false;
  await render(
    ui.ParadigmEditor,
    {
      draft: pronouns,
      locked,
      confirm: async () => {
        prompted = true;
        return false;
      },
      referencedIds: new Set([value.id]),
      agreements: [],
    },
    async (target) => {
      const checkbox = target.querySelector('[name="axisValue"]');
      checkbox.focus();
      assert.equal(style(checkbox).width, "16px");
      if (!locked) assert.equal(style(checkbox).outlineStyle, "solid");
      assert.equal(checkbox.disabled, locked);
      assert.equal(checkbox.checked, true);
      assert.equal(target.querySelector('[name="label"]').disabled, locked);
      checkbox.click();
      await ui.tick();
      assert.equal(prompted, !locked);
      assert.equal(checkbox.checked, true);
      assert.deepEqual(pronouns.config.axes[0].values, [value]);
    },
  );
}
console.log("Form controls rendered successfully");
