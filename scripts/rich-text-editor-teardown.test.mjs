import assert from "node:assert/strict";
import { rm } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { buildRichTextEditorHarness } from "./rich-text-editor-teardown/build-harness.mjs";

// Teardown contract for RichTextEditor:
// - destroying a focused or unfocused editor must not throw and must not call onChange;
// - a parent that needs the pending edit calls the exported flushPendingChanges() first;
// - a normal blur from a DOM event still calls onChange synchronously.
// The runes and legacy parents are bundled with the real editor and the client Svelte runtime.

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/rich-text-editor-teardown");

const window = new Window({ url: "http://localhost/" });
const { document } = window;
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (key in globalThis) continue;
  Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
// Node's experimental web storage globals warn on access; use the window's storage instead.
for (const key of ["localStorage", "sessionStorage"]) {
  Object.defineProperty(globalThis, key, { configurable: true, value: window[key] });
}

// The reported stack shows a blur dispatched synchronously from node.remove(), which Svelte calls
// while it removes a block's DOM. happy-dom, Chromium and WebKit do not dispatch that blur for a
// plain focus-then-remove, so the test models it: the blur fires while the node is still attached.
const originalRemove = window.Element.prototype.remove;
window.Element.prototype.remove = function removeWithBlur() {
  const active = document.activeElement;
  if (active && this.contains(active)) active.dispatchEvent(new window.Event("blur"));
  return originalRemove.call(this);
};

const reportedErrors = [];
window.addEventListener("error", (event) => reportedErrors.push(event.error ?? event.message));
process.on("unhandledRejection", (reason) => reportedErrors.push(reason));

const harness = await import(pathToFileURL(await buildRichTextEditorHarness(outDir)).href);

const DEBOUNCE_WAIT_MS = 250;
const wait = (ms) => new Promise((resolveWait) => window.setTimeout(resolveWait, ms));

// onChange calls seen by the parent, and what insideReactiveUpdate() returned in each blur listener.
let records = [];
let blurContexts = [];
const hosts = [];

function mountEditor(mountParent) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const handle = mountParent(container, (entityId, value) => records.push({ entityId, value }));
  hosts.push(handle);
  harness.flushSync();
  const pm = container.querySelector(".ProseMirror");
  assert.ok(pm?.editor, "RichTextEditor mounts a TipTap editor");
  pm.addEventListener("blur", () => blurContexts.push(harness.insideReactiveUpdate()));
  return { pm, editor: pm.editor, handle };
}

const failures = [];
async function scenario(name, run) {
  const errorsBefore = reportedErrors.length;
  records = [];
  blurContexts = [];
  const problems = [];
  try {
    await run();
  } catch (error) {
    problems.push(error.message);
  } finally {
    for (const handle of hosts.splice(0)) harness.flushSync(() => handle.setShown(false));
    await wait(DEBOUNCE_WAIT_MS);
  }
  const errors = reportedErrors.slice(errorsBefore).map((error) => String(error?.message ?? error));
  if (errors.length) problems.push(`reported errors: ${errors.join("; ")}`);
  if (problems.length) {
    failures.push(name);
    console.error(`not ok - ${name}\n  ${problems.join("\n  ")}`);
  } else {
    console.log(`ok - ${name}`);
  }
}

for (const focused of [true, false]) {
  await scenario(`continuous edits reach the parent before idle (focused=${focused})`, async () => {
    const { editor, pm } = mountEditor(harness.mountRunesParent);
    if (focused) pm.focus();
    const original = performance.now;
    let now = 0;
    performance.now = () => now;
    try {
      for (; now <= 500; now += 50) editor.commands.insertContent("x");
      await wait(30);
      assert.equal(records.length, 1);
      assert.equal(records[0].value.trim(), "xxxxxxxxxxx");
    } finally {
      performance.now = original;
    }
  });
}

await scenario("watcher disables editing during a pending debounce", async () => {
  const { editor, handle } = mountEditor(harness.mountRunesParent);
  editor.commands.insertContent("Last keystrokes");
  harness.flushSync(() => handle.setEditable(false));
  assert.equal(editor.isEditable, false);
  await wait(DEBOUNCE_WAIT_MS);
  handle.flushEditor();
  assert.deepEqual(records, [{ entityId: "A", value: "Last keystrokes\n" }]);
});

await scenario("More keeps the same document and selection and Escape closes only the focused toolbar", () => {
  const { pm, editor } = mountEditor(harness.mountRunesParent);
  const neighbour = mountEditor(harness.mountLegacyParent);
  const toolbar = (node) => node.closest(".editor-shell").querySelector('[role="toolbar"]');
  const more = (node) => [...toolbar(node).querySelectorAll("button")].find((button) => button.textContent === "More");
  const style = (node) => toolbar(node).querySelector('[aria-label="Text style"]');
  for (const label of ["Bold", "Italic", "Underline", "Link", "Link to lore entry", "Find and replace"]) {
    assert.ok(toolbar(pm).querySelector(`[aria-label="${label}"]`), label);
  }
  assert.equal(style(pm), null);
  harness.flushSync(() => more(neighbour.pm).click());
  editor.commands.insertContent("Observatory");
  editor.commands.setTextSelection({ from: 3, to: 7 });
  const selection = editor.state.selection.toJSON();
  const trigger = more(pm);
  harness.flushSync(() => trigger.click());
  assert.equal(trigger.getAttribute("aria-expanded"), "true");
  style(pm).focus();
  harness.flushSync(() =>
    style(pm).dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true })),
  );
  assert.equal(style(pm), null);
  assert.equal(document.activeElement, trigger);
  assert.ok(style(neighbour.pm));
  assert.equal(pm.editor, editor);
  assert.deepEqual(editor.state.selection.toJSON(), selection);
  assert.equal(editor.getText(), "Observatory");
  assert.equal(editor.commands.undo(), true);
  assert.equal(editor.getText(), "");
});

await scenario("native Undo and Redo affect only the editor receiving the menu command", () => {
  const left = mountEditor(harness.mountRunesParent);
  const right = mountEditor(harness.mountLegacyParent);
  for (const { editor } of [left, right]) editor.commands.insertContent("<p>Amber start.</p><p>Amber end.</p>");
  for (const [active, other] of [
    [left, right],
    [right, left],
  ]) {
    active.pm.focus();
    const history = (detail) =>
      active.pm.dispatchEvent(new window.CustomEvent("daena-history", { detail, bubbles: true, cancelable: true }));
    assert.equal(history("undo"), false);
    assert.equal(active.editor.getText(), "");
    assert.match(other.editor.getText(), /Amber end/);
    assert.equal(history("redo"), false);
    assert.match(active.editor.getText(), /Amber start/);
  }
});

async function renderDialog(component, props, test) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const app = harness.mount(component, { target, props });
  const button = (text) => [...target.querySelectorAll("button")].find((item) => item.textContent.trim() === text);
  try {
    harness.flushSync();
    await wait(0);
    await test(target, (label) => harness.flushSync(() => button(label).click()), app);
  } finally {
    await harness.unmount(app);
    target.remove();
  }
}

await scenario("Return submits the identity field without editing prose", async () => {
  const { editor } = mountEditor(harness.mountRunesParent);
  editor.commands.insertContent("Keeper of the southern light.");
  let saves = 0;
  await renderDialog(
    harness.EntityIdentityDialog,
    {
      entityName: "Mira",
      name: "Mira",
      typeGroups: [],
      typeLabel: String,
      workspaceLabel: String,
      onSave: () => saves++,
      onClose: () => {},
    },
    (target) => {
      const input = target.querySelector("#entity-edit-name");
      input.focus();
      input.value = "Mira Shore";
      harness.flushSync(() => input.dispatchEvent(new window.Event("input", { bubbles: true })));
      input.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      assert.equal(saves, 1);
      assert.equal(editor.getText(), "Keeper of the southern light.");
    },
  );
});

await scenario("invalid day stays unsaved until corrected, including a shorter month", async () => {
  for (const [value, part, input] of [
    ["2025-2-28", "day", 30],
    ["2025-1-31", "month", 2],
    ["2024-2-29", "year", 2025],
  ]) {
    const saves = [];
    await renderDialog(
      harness.DateEditor,
      { label: "Starts", value, onChange: (date) => saves.push(date), onClear: () => {} },
      (target) => {
        const change = (field, n) => {
          const el = target.querySelector('[aria-label="Starts ' + field + '"]');
          el.value = String(n);
          harness.flushSync(() => el.dispatchEvent(new window.Event("change", { bubbles: true })));
        };
        change(part, input);
        assert.deepEqual(saves, []);
        assert.match(target.textContent, /1 to 28/);
        change("day", 27);
        assert.deepEqual(saves, ["2025-2-27"]);
        assert.doesNotMatch(target.textContent, /not been saved/);
      },
    );
  }
});

await scenario("Escape and Cancel settle each language discard prompt exactly once", async () => {
  await renderDialog(harness.LanguageConfirm, {}, async (target, click) => {
    for (const action of ["Escape", "Cancel", "Escape"]) {
      const pending = harness.confirmLanguage("Unsaved changes", "Discard changes?");
      harness.flushSync();
      assert.equal(target.querySelectorAll('[role="alertdialog"]').length, 1);
      if (action === "Escape") {
        harness.flushSync(() => window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape" })));
      } else click(action);
      assert.equal(target.querySelector('[role="alertdialog"]'), null);
      assert.equal(await pending, false);
    }
  });
});

await scenario("a pending field form stays visible and dirty until Apply to draft or Cancel", async () => {
  let dirty = false;
  await renderDialog(
    harness.ModuleSchemaPanel,
    {
      projectOpen: true,
      pluginId: "daena.lore",
      packageManifest: {
        schemas: [{ namespace: "lore", entityTypes: [{ id: "person", name: "Person" }], fields: [] }],
        templates: [],
      },
      overlay: { version: 1, customFields: [{ key: "loyalty", label: "Loyalty", type: "number" }] },
      onDirtyChange: (value) => (dirty = value),
      onPreview: async () => ({ ok: true }),
      onSave: async () => {},
    },
    async (target, click) => {
      const tab = (name) =>
        Array.from(target.querySelectorAll('[role="tab"]')).find((item) => item.textContent.trim().startsWith(name));
      harness.flushSync(() => tab("Fields").click());
      harness.flushSync(() => target.querySelector('[aria-label="Edit Loyalty"]').click());
      const input = Array.from(target.querySelectorAll("input")).find((el) => el.value === "Loyalty");
      assert.equal(dirty, false);
      input.value = "Fealty";
      harness.flushSync(() => input.dispatchEvent(new window.Event("input", { bubbles: true })));
      assert.ok(dirty);
      assert.match(target.textContent, /Unsaved field edits/);
      assert.ok(tab("Types").disabled);
      assert.ok(target.querySelector(".save-button").disabled);
      click("Apply to draft");
      assert.ok(dirty);
      assert.equal(tab("Types").disabled, false);
      assert.equal(target.querySelector(".save-button").disabled, false);
      harness.flushSync(() => tab("Types").click());
      harness.flushSync(() => tab("Fields").click());
      assert.match(target.textContent, /Fealty/);
    },
  );
});

await scenario("both endpoints, custom parent label and intentional date exceptions", async () => {
  for (const parent of ["Ada Frost", "Bryn Moss"]) {
    const saved = [];
    await renderDialog(
      harness.RelationshipMetadataDialog,
      {
        relationship: {
          id: "link",
          source_id: "p",
          target_id: "c",
          relationship_type: "family_parent_of",
          metadata: JSON.stringify({ kind: "custom", start: "1890", end: "1880" }),
        },
        entities: [
          { id: "p", name: parent },
          { id: "c", name: "Cato Reed" },
        ],
        definition: {
          metadataFields: [
            { key: "kind", type: "enum", options: ["custom"], label: "Parent type" },
            { key: "customLabel", type: "text", label: "Custom label" },
            { key: "start", type: "date", label: "Starts" },
            { key: "end", type: "date", label: "Ends" },
          ],
        },
        onClose() {},
        onSave: (data) => saved.push(data),
      },
      async (target, click) => {
        assert.match(target.querySelector("h2").textContent, /^Edit /);
        const heading = target.querySelector(".relationship-summary").textContent;
        assert.ok(heading.includes(parent) && heading.indexOf(parent) < heading.indexOf("Cato Reed"));
        assert.match(target.textContent, /earlier than/);
        for (const label of ["", "   ", "Foster"]) {
          const input = target.querySelector("#relationship-link-customLabel");
          input.value = label;
          input.dispatchEvent(new window.Event("input", { bubbles: true }));
          click("Save details");
          await wait(0);
          if (!label.trim()) assert.match(target.textContent, /Enter a custom label/);
        }
        assert.deepEqual(saved, [{ kind: "custom", start: "1890", end: "1880", customLabel: "Foster" }]);
      },
    );
  }
});

await scenario(
  "Profile rejects invalid resources and dates without dropping valid edits or rewriting dated scores",
  async () => {
    let profile = {
      schemaVersion: 1,
      components: [
        { id: "class", name: "Class", kind: "tag", value: { type: "text", value: null } },
        { id: "str", name: "Strength", kind: "attribute", min: 1, max: 21, value: { type: "number", value: 18 } },
        {
          id: "mod",
          name: "Modifier",
          kind: "derived",
          formula: "floor(({str} - 10) / 2)",
          dependencies: ["str"],
          value: { type: "number", value: null },
        },
        {
          id: "hp",
          name: "Hit Points",
          kind: "resource",
          value: { type: "resource", current: 12, max: 20, unit: "hp" },
        },
      ],
    };
    const changes = [];
    const original = window.__TAURI_INTERNALS__;
    const originalEvent = globalThis.CustomEvent;
    globalThis.CustomEvent = window.CustomEvent;
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, { method, payload }) => {
        assert.equal(cmd, "trusted_module_rpc");
        const record = (id, value) => ({
          id,
          value,
          revision: "1",
          collection: payload.collection,
          owner_entity_id: "person",
          created_at: id,
        });
        if (method === "record.create" && payload.collection === "profile-preset")
          return record(crypto.randomUUID(), payload.value);
        if (method === "record.list")
          return payload.collection === "profile"
            ? [record("sheet", profile)]
            : payload.collection === "profile-change"
              ? changes
              : [];
        if (method === "record.update" && payload.collection === "profile") {
          profile = JSON.parse(JSON.stringify(payload.value));
          return record("sheet", profile);
        }
        if (method === "record.create" && payload.collection === "profile-change") {
          const row = record(String(changes.length), JSON.parse(JSON.stringify(payload.value)));
          changes.push(row);
          return row;
        }
        throw Error("Unexpected " + method + " " + payload.collection);
      },
    };
    try {
      await renderDialog(
        harness.ProfileEditor,
        { projectId: "p", entityId: "person", entityName: "Mira", open: true },
        async (target, click) => {
          const get = (name) => target.querySelector('[aria-label="' + name + '"]');
          const enter = (name, value) => inputValue(get(name), value);
          const setDate = (label, year) => inputValue(get(label + " year"), String(year), "change");
          click("Edit starting values");
          for (const invalid of [22, 0]) {
            enter("Strength", invalid);
            assert.match(target.textContent, /Strength is (above|below)/);
            assert.ok(target.querySelector(".dialog-footer .primary-button").disabled);
            assert.equal(profile.components[1].value.value, 18);
          }
          enter("Strength", 18);
          enter("Hit Points current", 25);
          assert.match(target.textContent, /Hit Points current cannot exceed max/);
          enter("Hit Points current", 12);
          enter("Class", "Ranger");
          click("Save starting values");
          await wait(15);
          assert.equal(profile.components[0].value.value, "Ranger");
          assert.equal(changes.length, 0);
          click("Record change");
          setDate("Change date", 1200);
          inputValue(get("Change date month"), "2", "change");
          inputValue(get("Change date day"), "30", "change");
          await wait(5);
          assert.ok([...target.querySelectorAll("button")].find((b) => b.textContent.trim() === "Set values").disabled);
          inputValue(get("Change date day"), "27", "change");
          await wait(5);
          click("Set values");
          enter("Strength", 12);
          click("Save 1 change");
          await wait(15);
          assert.equal(changes.length, 1);
          const score = (year) => harness.evaluateProfile(harness.foldProfile(profile, changes, year));
          assert.equal(score("1200-2-1").get("str"), 18);
          assert.equal(score("1200-2-27").get("str"), 12);
          click("Latest");
          click("Record change");
          setDate("Change date", 1201);
          click("Set values");
          harness.flushSync(() => get("Increase Strength").click());
          harness.flushSync(() => get("Increase Strength").click());
          enter("Hit Points current", 16);
          inputValue(target.querySelector('input[placeholder="Optional"]'), "Training");
          assert.equal(changes.length, 1);
          click("Back to Profile");
          assert.equal(harness.dialogState.current.kind, "save");
          harness.resolveDialog(null);
          await wait(5);
          assert.equal(get("Strength").value, "14");
          click("Save 2 changes");
          await wait(20);
          assert.equal(changes.length, 2);
          assert.equal(changes[1].value.patches.length, 2);
          assert.equal(changes[1].value.reason, "Training");
          assert.equal(score("1201").get("mod"), 2);
          click("Latest");
          click("Record change");
          setDate("Change date", 1158);
          click("Set values");
          inputValue(target.querySelector('input[placeholder="Optional"]'), "No score edit");
          assert.ok(target.querySelector(".dialog-footer .primary-button").disabled);
          enter("Strength", 19);
          assert.match(target.textContent, /Later entries/);
          click("Save 1 change");
          await wait(15);
          assert.equal(score("1157").get("str"), 18);
          assert.equal(score("1158").get("str"), 19);
          assert.equal(score(undefined).get("str"), 14);
          assert.equal(changes.length, 3);
          click("Values");
          setDate("As of", 1157);
          assert.equal(get("Strength").textContent, "18");
          click("Record change");
          setDate("Change date", 1201);
          click("Edit manual entry");
          click("Back to Profile");
          await wait(5);
          assert.equal(get("As of year").value, "1157");
          assert.equal(get("Strength").textContent, "18");
          assert.equal(changes.length, 3);
          click("Starting values");
          assert.ok(!target.textContent.includes("Edit starting values"));
          click("Customize this Profile");
          click("Strength");
          assert.ok(
            [...target.querySelectorAll("button")].find((b) => b.textContent.trim() === "Remove field").disabled,
          );
          inputValue(get("Field name"), "Might");
          click("Save this Profile");
          await wait(15);
          assert.equal(profile.components[1].name, "Might");
          assert.equal(score("1201").get("str"), 14);
          assert.equal(profile.components[1].value.value, 18);
        },
      );
    } finally {
      window.__TAURI_INTERNALS__ = original;
      globalThis.CustomEvent = originalEvent;
    }
  },
);

function inputValue(el, value, event = "input") {
  el.value = value;
  harness.flushSync(() => el.dispatchEvent(new window.Event(event, { bubbles: true })));
}
await scenario("partial dates keep their precision and incomplete drafts block submission", async () => {
  for (const value of ["", "1500", "1500-6"]) {
    const writes = [];
    await renderDialog(
      harness.DateEditor,
      { label: "Starts", value, onChange: (next) => writes.push(next), onClear: () => writes.push(null) },
      (target) => {
        assert.ok(target.querySelector(".date-time-add").disabled);
        if (value === "1500-6") return;
        inputValue(target.querySelector('[aria-label="Starts day"]'), 19, "change");
        assert.match(target.textContent, value ? /Enter a month/ : /Enter a year/);
        assert.equal(target.querySelector('[aria-label="Starts year"]').checkValidity(), !!value);
        assert.equal(target.querySelector('[aria-label="Starts month"]').checkValidity(), false);
        assert.deepEqual(writes, []);
        inputValue(target.querySelector('[aria-label="Starts month"]'), 6, "change");
        if (!value) inputValue(target.querySelector('[aria-label="Starts year"]'), 1500, "change");
        assert.deepEqual(writes, ["1500-6-19"]);
      },
    );
  }
});

const pressReturn = (el) =>
  harness.flushSync(() => el.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
const optionsPage = (items) => ({ items, total: items.length, offset: 0, limit: 20, hasMore: false });

await scenario("Return adds a namesake once and cannot toggle it off", async () => {
  const added = [];
  const namesakes = ["west", "east"].map((id) => ({ id, name: "Bayport", context: "#" + id }));
  await renderDialog(
    harness.RelationshipPicker,
    {
      field: { label: "Origin", targetEntityTypes: ["place"] },
      selectedIds: [],
      search: async () => optionsPage(namesakes),
      onChange: (ids) => added.push(ids),
    },
    async (target) => {
      const input = target.querySelector("input");
      input.focus();
      await wait(15);
      assert.match(target.textContent, /Bayport#west.*Bayport#east/s);
      pressReturn(input);
      pressReturn(input);
      assert.deepEqual(added, [["west"]]);
    },
  );
});

await scenario("Calendar section jumps and reordering keep one draft and follow focus", async () => {
  await renderDialog(
    harness.CalendarEditor,
    { entityId: "coast", context: { records: { list: async () => [] }, relationships: { list: async () => [] } } },
    async (target, click) => {
      click("Configure calendar");
      target.querySelectorAll(".calendar-presets button")[1].click();
      await wait(0);
      const first = () => target.querySelector(".months input");
      const down = target.querySelector('[aria-label="Move January down"]');
      down.click();
      await wait(0);
      assert.equal(first().value, "February");
      assert.equal(document.activeElement, down);
      inputValue(first(), "Frost");
      for (const section of ["Epoch", "Display", "Months"]) {
        click(section);
        assert.equal(document.activeElement.dataset.section, section.toLowerCase());
      }
      assert.equal(first().value, "Frost");
      target.querySelector('[aria-label="Remove Frost"]').click();
      await wait(0);
      assert.equal(first().value, "January");
      assert.equal(document.activeElement, first());
    },
  );
});

await scenario("Add era waits for a name and creates one link to the source calendar", async () => {
  const writes = [];
  let opened;
  await renderDialog(
    harness.CalendarEditor,
    {
      context: {
        records: { list: async () => [] },
        relationships: { list: async () => [] },
        entities: {
          create: async (payload) => {
            writes.push(payload);
            return { ...payload, id: "sails" };
          },
        },
      },
      entityId: "coast",
      onEraCreated: (era) => (opened = era.id),
    },
    async (target, click) => {
      const name = () => target.querySelector(".calendar-era-list input");
      click("Add era");
      await wait(0);
      assert.equal(document.activeElement, name());
      inputValue(name(), "   ");
      click("Create era");
      inputValue(name(), "Winter");
      click("Cancel");
      await wait(0);
      assert.equal(document.activeElement.textContent.trim(), "Add era");
      assert.deepEqual(writes, []);
      click("Add era");
      assert.equal(name().value, "");
      inputValue(name(), " Age of Sails ");
      click("Create era");
      await wait(0);
      assert.deepEqual(writes, [
        { name: "Age of Sails", type: "daena.timeline:era", relationships: { calendar: ["coast"] } },
      ]);
      assert.equal(opened, "sails");
    },
  );
});

await scenario("Relationship previews are reachable inside the fields dialog and dismiss first", async () => {
  let closed = false;
  const entity = { id: "place", name: "The Glass Coast", entity_type: "daena.lore:place" };
  let opened;
  await renderDialog(
    harness.EntityFieldsDialog,
    {
      title: "Captain Elian Rook",
      tabs: [{ id: "relationships", label: "Relationships" }],
      activeTab: "relationships",
      entities: [entity],
      onOpenEntity: (target) => (opened = target.id),
      onClose: () => (closed = true),
    },
    async (root) => {
      await wait(35);
      const dialog = root.querySelector("[role=dialog]");
      const trigger = document.createElement("button");
      trigger.className = "related-item-trigger";
      trigger.dataset.entityId = entity.id;
      dialog.querySelector("[role=tabpanel]").append(trigger);
      trigger.click();
      await wait(10);
      const open = dialog.querySelector(".entity-hover-card button");
      assert.ok(open && document.activeElement === open);
      open.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
      await wait(10);
      assert.equal(closed, false);
      assert.ok(document.activeElement === trigger && !dialog.querySelector(".entity-hover-card"));
      trigger.click();
      await wait(10);
      dialog.querySelector(".entity-hover-card button").click();
      assert.equal(opened, entity.id);
      assert.equal(closed, true);
    },
  );
});

await scenario("event Profile guards drafts on Escape, tab change and Done", async () => {
  const original = window.__TAURI_INTERNALS__;
  const event = globalThis.CustomEvent;
  globalThis.CustomEvent = window.CustomEvent;
  const people = ["Rowan", "Mira"];
  const links = [];
  const records = new Map();
  const profile = {
    schemaVersion: 1,
    components: [{ id: "c", kind: "attribute", name: "Courage", value: { type: "number", value: 4 } }],
  };
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      if (cmd === "project_get_entity") return { id: args.id, name: args.id, revision: "1" };
      if (cmd === "project_list_fields") return [{ key: "startsAt", value: "1175" }];
      const { method, payload } = args;
      const owner = payload.ownerEntityId;
      const record = {
        id: owner,
        owner_entity_id: owner,
        revision: "1",
        created_at: "2026",
        collection: payload.collection,
        value: payload.value,
      };
      if (method === "record.list")
        return payload.collection === "profile"
          ? [{ ...record, value: profile }]
          : records.has(owner)
            ? [records.get(owner)]
            : [];
      if (method === "record.create" || method === "record.update") {
        records.set(owner, record);
        return record;
      }
      if (method === "relationship.list") return links;
      if (method === "relationship.create") {
        const link = { ...payload, id: payload.target_id, revision: "1" };
        links.push(link);
        return link;
      }
      throw Error(method);
    },
  };
  try {
    const props = {
      projectId: "p",
      eventId: "siege",
      eventDate: "1175",
      ownerTypes: ["person"],
      search: async (q) =>
        optionsPage(people.filter((id) => !q.excludeIds.includes(id)).map((id) => ({ id, name: id }))),
    };
    await renderDialog(harness.ProfileEventChanges, props, async (target, click, app) => {
      for (const name of people) {
        const picker = target.querySelector("input[type=search]");
        picker.blur();
        picker.focus();
        await wait(15);
        pressReturn(picker);
        await wait(10);
        assert.ok(target.textContent.includes(name), target.textContent);
      }
      const section = (name) =>
        [...target.querySelectorAll("li")].find((li) => li.querySelector("strong")?.textContent === name);
      const draft = (name, value) => {
        const [score, reason] = section(name).querySelectorAll("input");
        inputValue(score, value);
        inputValue(reason, name + value);
      };
      const save = async (name) => {
        section(name).querySelector(".primary-button").click();
        await wait(15);
      };
      draft("Rowan", 8);
      await renderDialog(
        harness.EntityFieldsDialog,
        {
          title: "Siege",
          tabs: [{ id: "profile", label: "Profile" }],
          activeTab: "profile",
          beforeLeaveProfile: () => app.canLeave(),
          onClose: () => {},
        },
        async (dialog) => {
          dialog.querySelector("[role=dialog]").dispatchEvent(
            new window.KeyboardEvent("keydown", {
              key: "Escape",
              bubbles: true,
              cancelable: true,
            }),
          );
          assert.match(harness.dialogState.current.message, /Rowan/);
          harness.resolveDialog(null);
          await wait(5);
          assert.equal(section("Rowan").querySelector("input").value, "8");
          assert.equal(records.size, 0);
        },
      );
      draft("Mira", 6);
      await save("Rowan");
      assert.equal(section("Mira")?.querySelector("input").value, "6", target.textContent);
      await save("Mira");
      assert.equal(links.length, 2);
      draft("Rowan", 7);
      draft("Mira", 9);
      await save("Mira");
      assert.equal(section("Rowan").querySelector("input").value, "7");
      let closed = false;
      await renderDialog(
        harness.EntityFieldsDialog,
        {
          title: "Siege",
          tabs: [
            { id: "profile", label: "Profile" },
            { id: "relationships", label: "Relationships" },
          ],
          activeTab: "profile",
          beforeLeaveProfile: () => app.canLeave(),
          onClose: () => (closed = true),
        },
        async (dialog, action) => {
          assert.doesNotMatch(dialog.textContent, /Changes save automatically/);
          action("Relationships");
          assert.match(harness.dialogState.current.message, /Rowan/);
          harness.resolveDialog(null);
          await wait(5);
          assert.equal(dialog.querySelector("[aria-selected=true]").textContent.trim(), "Profile");
          const escape = () =>
            dialog
              .querySelector("[role=dialog]")
              .dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
          assert.equal(escape(), false);
          assert.match(harness.dialogState.current.message, /Rowan/);
          harness.resolveDialog(null);
          await wait(5);
          assert.ok(!closed);
          assert.equal(section("Rowan").querySelector("input").value, "7");
          action("Done");
          assert.ok(!closed);
          harness.resolveDialog(null);
          await wait(5);
          escape();
          harness.resolveDialog("save");
          await wait(20);
          assert.ok(closed, target.textContent);
          assert.equal(records.get("Rowan").value.reason, "Rowan7");
          assert.equal(records.get("Mira").value.reason, "Mira9");
          closed = false;
          draft("Rowan", 2);
          escape();
          harness.resolveDialog("discard");
          await wait(5);
          assert.ok(closed);
          assert.equal(records.get("Rowan").value.reason, "Rowan7");
        },
      );
    });
    const removed = [];
    const timeline = {
      relationships: {
        list: async () => [
          ...links.map((link) => ({ id: link.id, targetId: link.target_id, type: link.relationship_type })),
          { id: "old", type: "changes_profile", targetId: "Rowan" },
          { id: "other", type: "born_in", targetId: "Rowan" },
        ],
        delete: async (id) => removed.push(id),
      },
    };
    await harness.deleteProfile(
      {
        records: {
          list: async () => [records.get("Rowan")],
          delete: async (collection, id, owner) => assert.equal(owner, "Rowan"),
        },
      },
      "Rowan",
      { id: "profile", revision: "1" },
      timeline,
    );
    assert.deepEqual(removed, ["Rowan", "old"]);
  } finally {
    if (harness.dialogState.current) harness.resolveDialog(null);
    window.__TAURI_INTERNALS__ = original;
    globalThis.CustomEvent = event;
  }
});

async function withProfileSetup(test, entityType = "daena.lore:person", hidePresets = false) {
  const original = window.__TAURI_INTERNALS__;
  const custom = globalThis.CustomEvent;
  globalThis.CustomEvent = window.CustomEvent;
  const presets = [];
  const db = { sheet: null, presets, defaults: null, fail: false, writes: 0 };
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, { method, payload }) => {
      if (payload.collection === "profile-defaults") {
        if (method === "record.list") return db.defaults ? [db.defaults] : [];
        assert.equal(payload.ownerEntityId, undefined);
        assert.equal(method, db.defaults ? "record.update" : "record.create");
        if (db.defaults && payload.expectedRevision !== db.defaults.revision) throw Error("Revision conflict");
        db.defaults = { ...payload, revision: String(Number(db.defaults?.revision ?? 0) + 1) };
        return db.defaults;
      }
      const isPreset = payload.collection === "profile-preset";
      if (method === "record.list")
        return isPreset ? presets : payload.collection === "profile" && db.sheet ? [db.sheet] : [];
      const record = { ...payload, revision: "1", id: payload.id ?? (isPreset ? crypto.randomUUID() : "sheet") };
      if (isPreset) {
        if (hidePresets) record.value = { ...record.value, hidden: true };
        if (method === "record.update") {
          const index = presets.findIndex((p) => p.id === record.id);
          assert.ok(index >= 0);
          record.revision = String(Number(presets[index].revision) + 1);
          presets[index] = record;
        } else presets.push(record);
      } else {
        if (payload.collection !== "profile" || method !== "record.create")
          throw Error("Unexpected " + method + " " + payload.collection);
        if (db.fail) throw Error("Cannot save Rowan");
        db.writes++;
        db.sheet = record;
      }
      return record;
    },
  };
  const props = {
    projectId: "p",
    entityId: "person",
    entityName: "Rowan",
    entityType,
    open: true,
    entityTypeOptions: [
      { id: "daena.lore:person", label: "Person" },
      { id: "daena.lore:artifact", label: "Artifact" },
      { id: "daena.lore:traveler", label: "Traveler" },
    ],
  };
  try {
    await renderDialog(harness.ProfileEditor, props, async (target, click) => {
      const get = (name) => target.querySelector('[aria-label="' + name + '"]');
      const choose = (name) => {
        const button = [...target.querySelectorAll(".preset-card")].find(
          (b) => b.querySelector("strong").textContent.trim() === name,
        );
        assert.ok(button, "missing preset " + name);
        harness.flushSync(() => button.click());
      };
      await test({ db, get, choose, target, click });
    });
    if (db.sheet)
      await renderDialog(harness.ProfileEditor, props, async (target, click) => {
        click("Overview");
        assert.ok(target.querySelector(".profile-card"));
        assert.equal(db.writes, 1);
      });
  } finally {
    if (harness.dialogState.current) harness.resolveDialog(null);
    window.__TAURI_INTERNALS__ = original;
    globalThis.CustomEvent = custom;
  }
}

await scenario("Project defaults apply on reopen and leave selected drafts alone", () =>
  withProfileSetup(async ({ db, target, get, choose, click }) => {
    assert.equal(db.defaults, null);
    assert.match(target.textContent, /Choose a starting point/);
    assert.equal(target.querySelector('[aria-pressed="true"]'), null);
    choose("Fantasy Character");
    inputValue(get("Agility"), "7");
    inputValue(get("Search fields"), "summon");
    assert.equal(target.querySelectorAll("[data-field]").length, 1);
    inputValue(get("Summoning"), "3");
    inputValue(get("Search fields"), "");
    assert.equal(get("Agility").value, "7");
    assert.equal(get("Summoning").value, "3");
    click("Use by default for Person");
    await wait(10);
    const id = (name) => db.presets.find((p) => p.value.name === name).id;
    assert.equal(db.defaults.value.defaults["daena.lore:person"], id("Fantasy Character"));
    assert.equal(get("Agility").value, "7");
    click("Presets");
    await wait(12);
    inputValue(get("Default entity type"), "daena.lore:artifact", "change");
    inputValue(get("Default preset for Artifact"), id("Starship"), "change");
    click("Use by default for Artifact");
    await wait(12);
    assert.equal(db.defaults.value.defaults["daena.lore:artifact"], id("Starship"));
    click("Done");
    await wait(5);
    assert.equal(get("Agility").value, "7");
    click("Cancel");
    harness.resolveDialog(true);
    await wait(8);
    click("Add Profile");
    await wait(15);
    assert.equal(get("Agility").value, "5");
    click("Start blank");
    window.dispatchEvent(new window.CustomEvent("daena:profile-changed", { detail: { entityId: "person" } }));
    await wait(10);
    assert.equal(target.querySelector(".blank").getAttribute("aria-pressed"), "true");
    db.defaults.revision = "3";
    click("Clear default");
    await wait(10);
    assert.match(target.textContent, /Revision conflict/);
    click("Clear default");
    await wait(10);
    assert.deepEqual(db.defaults.value.defaults, { "daena.lore:artifact": id("Starship") });
    assert.equal(db.writes, 0);
  }),
);

await scenario("Unknown ratings and calculated inputs remain visible until supplied", () =>
  withProfileSetup(async ({ target, get, choose, click }) => {
    choose("Fantasy Faction");
    inputValue(get("Military Power"), "90");
    assert.equal(get("Overall Power").textContent, "Unset");
    assert.match(target.textContent, /Political Influence \(unset\)/);
    inputValue(get("Economic Power"), "0");
    inputValue(get("Political Influence"), "0");
    assert.equal(get("Overall Power").textContent, "30");
    inputValue(get("Military Power"), "");
    inputValue(get("Political Influence"), "");
    inputValue(get("Economic Power"), "");
    click("Create Profile");
    await wait(15);
    const overview = target.querySelector(".profile-card").textContent;
    assert.match(overview, /Military Power.*Unset/s);
    assert.match(overview, /Overall Power.*Unset/s);
  }),
);

await scenario(
  "Ancestry preserves capped scores and custom speed in setup, starting corrections and dated changes",
  () =>
    withProfileSetup(async ({ get, choose, click }) => {
      choose("D&D Character");
      inputValue(get("Strength"), "30");
      inputValue(get("Speed"), "45");
      const toggle = () => {
        inputValue(get("Ancestry"), "mountain-dwarf", "change");
        assert.equal(get("Strength").value, "30");
        assert.equal(get("Speed").value, "25");
        inputValue(get("Ancestry"), "", "change");
        assert.equal(get("Strength").value, "30");
        assert.equal(get("Speed").value, "45");
      };
      toggle();
      click("Create Profile");
      await wait(15);
      click("Edit starting values");
      toggle();
      click("Back to Profile");
      await wait(5);
      click("Record change");
      inputValue(get("Change date year"), "1158", "change");
      click("Set values");
      toggle();
      inputValue(get("Ancestry"), "mountain-dwarf", "change");
      inputValue(get("Strength"), "28");
      inputValue(get("Ancestry"), "", "change");
      assert.equal(get("Strength").value, "28");
      assert.equal(get("Speed").value, "45");
      inputValue(get("Strength"), "30");
      click("Back to Profile");
    }),
);

await scenario("Narrative traits start unset and stay descriptive", () =>
  withProfileSetup(async ({ db, get, choose, click }) => {
    choose("Narrative Character");
    inputValue(get("Learned ability"), "Reading tides");
    click("Create Profile");
    await wait(15);
    assert.deepEqual(
      db.sheet.value.components.map((c) => c.value.value),
      [null, null, "Reading tides"],
    );
  }),
);

await scenario("Create a custom Profile with ranked and descriptive fields without a new preset", () =>
  withProfileSetup(async ({ db, target, get, choose, click }) => {
    choose("Custom");
    assert.ok(target.querySelector(".dialog-footer .primary-button").disabled);
    async function add(name, kind, ranks) {
      click("Add field");
      inputValue(target.querySelector('input[placeholder="Courage"]'), name);
      inputValue(target.querySelector("form select"), kind, "change");
      if (ranks) inputValue(target.querySelector("form label.wide input"), ranks);
      click("Add to Profile");
      await wait(1);
      assert.ok(get(name), name);
    }
    await add("Sailing", "proficiency", "Novice, Adept, Expert");
    inputValue(get("Sailing"), "Adept", "change");
    await add("Motto", "trait");
    inputValue(get("Motto"), "Hold fast");
    await add("Injured", "condition");
    inputValue(get("Injured"), "false", "change");
    await add("Courage", "attribute");
    inputValue(get("Courage"), "0");
    await add("Luck", "attribute");
    assert.equal(db.writes, 0);
    click("Create Profile");
    await wait(15);
    assert.deepEqual(
      db.sheet.value.components.map((c) => c.value.value),
      ["Adept", "Hold fast", false, 0, null],
    );
    assert.equal(db.presets.length, 16);
    assert.match(target.querySelector(".profile-card").textContent, /Adept/);
  }, "daena.lore:traveler"),
);

await scenario("Start blank creates a text-only Profile even with every preset hidden", () =>
  withProfileSetup(
    async ({ db, get, click, target }) => {
      assert.equal(target.querySelectorAll(".preset-card").length, 0);
      assert.equal(target.querySelector(".blank").getAttribute("aria-pressed"), "true");
      click("Add field");
      inputValue(target.querySelector('input[placeholder="Courage"]'), "Vulnerability");
      inputValue(target.querySelector("form select"), "trait", "change");
      click("Add to Profile");
      await wait(1);
      inputValue(get("Vulnerability"), "Fear of heights");
      click("Create Profile");
      await wait(10);
      assert.equal(db.sheet.value.presetOrigin, undefined);
      assert.equal(db.sheet.value.components.length, 1);
      assert.match(target.querySelector(".profile-card").textContent, /Fear of heights/);
      assert.ok(db.presets.every((preset) => preset.value.hidden));
    },
    "daena.lore:traveler",
    true,
  ),
);

await scenario("Starting values stay local across search, invalid scores, discard prompts and failed creation", () =>
  withProfileSetup(async ({ db, target, get, choose, click }) => {
    assert.equal(target.querySelectorAll(".preset-card").length, 16);
    for (const preset of db.presets) {
      choose(preset.value.name);
      assert.equal(target.querySelectorAll("[data-field]").length, preset.value.components.length, preset.value.name);
    }
    inputValue(get("Search presets"), "D&D Character");
    assert.equal(target.querySelectorAll(".preset-card").length, 1);
    choose("D&D Character");
    inputValue(get("Search presets"), "");
    inputValue(get("Ancestry"), "mountain-dwarf", "change");
    assert.equal(get("Speed").value, "25");
    assert.equal(get("Strength Modifier").textContent, "1");
    assert.equal(get("Species"), null);
    inputValue(get("Ancestry"), "", "change");
    assert.equal(get("Strength").value, "10");
    inputValue(get("Strength"), "18");
    assert.equal(get("Strength Modifier").textContent, "4");
    inputValue(get("Hit Points current"), "12");
    inputValue(get("Hit Points max"), "9");
    assert.ok(target.querySelector(".dialog-footer .primary-button").disabled);
    assert.match(target.textContent, /Hit Points current cannot exceed max/);
    inputValue(get("Hit Points max"), "15");
    choose("Fantasy Character");
    assert.equal(harness.dialogState.current.confirmLabel, "Discard");
    harness.resolveDialog(false);
    await wait(2);
    assert.equal(get("Strength").value, "18");
    assert.equal(db.writes, 0);
    db.fail = true;
    click("Create Profile");
    await wait(10);
    assert.match(target.textContent, /Cannot save Rowan/);
    assert.equal(get("Strength").value, "18");
    db.fail = false;
    click("Create Profile");
    await wait(10);
    assert.equal(db.writes, 1);
    assert.equal(db.sheet.value.components[0].value.value, 18);
    assert.equal(db.presets.find((p) => p.value.name === "D&D Character").value.components[0].value.value, 10);
    assert.equal(target.querySelector('[aria-selected="true"]').textContent, "Overview");
  }),
);

await scenario("A late preset reload preserves a redistributed starting draft", () =>
  withProfileSetup(async ({ db, get, choose, click, target }) => {
    window.dispatchEvent(new window.CustomEvent("daena:profile-changed", { detail: { entityId: "person" } }));
    choose("Fantasy Character");
    inputValue(get("Agility"), "7");
    inputValue(get("Presence"), "3");
    await wait(10);
    assert.match(target.querySelector('.preset-card[aria-pressed="true"]').textContent, /Fantasy Character/);
    assert.equal(get("Agility").value, "7");
    click("Create Profile");
    await wait(10);
    const scores = harness.evaluateProfile(db.sheet.value);
    assert.equal(scores.get("attribute-agility"), 7);
    assert.equal(scores.get("attribute-presence"), 3);
  }),
);

await scenario("Fantasy allocation can be undone, restored or discarded via Escape", () =>
  withProfileSetup(async ({ db, target, get, choose, click }) => {
    choose("Fantasy Character");
    assert.match(target.textContent, /40 of 40 assigned/);
    click("Distribute from zero");
    assert.equal(get("Agility").value, "0");
    click("Undo redistribution");
    assert.equal(get("Agility").value, "5");
    harness.flushSync(() => get("Increase Agility").click());
    assert.match(target.textContent, /41 of 40 assigned/);
    assert.ok(!target.querySelector(".dialog-footer .primary-button").disabled);
    harness.flushSync(() => get("Restore Agility").click());
    assert.equal(get("Agility").value, "5");
    inputValue(get("Agility"), "7");
    inputValue(get("Presence"), "3");
    get("Agility").dispatchEvent(
      new window.KeyboardEvent("keydown", { bubbles: true, key: "Escape", cancelable: true }),
    );
    assert.equal(harness.dialogState.current.confirmLabel, "Discard");
    harness.resolveDialog(false);
    await wait(1);
    assert.equal(get("Presence").value, "3");
    click("Start blank");
    harness.resolveDialog(true);
    await wait(1);
    assert.equal(target.querySelectorAll("[data-field]").length, 0);
    click("Cancel");
    await wait(1);
    assert.equal(db.writes, 0);
    assert.equal(target.querySelector('[role="dialog"]'), null);
  }),
);

await scenario("Preset exit offers Save only when the editor accepts the draft", () =>
  withProfileSetup(async ({ click, target }) => {
    click("Presets");
    await wait(15);
    click("New preset");
    click("Add field");
    const input = target.querySelector('[aria-label="Preset name"]');
    const escape = () => input.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    escape();
    assert.equal(harness.dialogState.current.kind, "draft");
    assert.equal(harness.dialogState.current.saveLabel, undefined);
    harness.resolveDialog(null);
    await wait(5);
    inputValue(input, "Navigator");
    escape();
    assert.equal(harness.dialogState.current.saveLabel, "Save preset");
    harness.resolveDialog("discard");
    await wait(5);
    assert.ok(!target.querySelector('[aria-label="Preset name"]'));
  }),
);

await scenario("Project edits, hide and reset preserve the in-progress Profile and affect future selections", () =>
  withProfileSetup(async ({ db, click, target, get, choose }) => {
    choose("Fantasy Character");
    inputValue(get("Agility"), "7");
    click("Use by default for Person");
    await wait(10);
    const preference = db.defaults.value.defaults["daena.lore:person"];
    const stored = () => db.presets.find((p) => p.value.name === "Fantasy Character").value;
    const fantasy = () =>
      [...target.querySelectorAll('[aria-labelledby="preset-manager-title"] li')].find((li) =>
        li.textContent.includes("Fantasy Character"),
      );
    const action = (label, root = fantasy()) =>
      harness.flushSync(() => [...root.querySelectorAll("button")].find((b) => b.textContent.trim() === label).click());
    const manager = () => target.querySelector('[aria-labelledby="preset-manager-title"]');
    click("Presets");
    await wait(10);
    action("Edit");
    action("Agility", manager());
    inputValue(manager().querySelector('[aria-label="Agility"]'), "9");
    click("Save preset");
    await wait(15);
    assert.equal(stored().components.find((c) => c.name === "Agility").value.value, 9);
    action("Done", manager());
    await wait(2);
    assert.equal(get("Agility").value, "7");
    click("Presets");
    await wait(10);
    action("Use");
    harness.resolveDialog(true);
    await wait(10);
    assert.equal(get("Agility").value, "9");
    click("Create Profile");
    await wait(15);
    click("Manage presets");
    await wait(10);
    action("Hide");
    await wait(10);
    assert.equal(stored().hidden, true);
    assert.match(manager().textContent, /saved preset is hidden/);
    action("Reset");
    const confirm = () => manager().querySelector('[role="alertdialog"]');
    assert.match(confirm().textContent, /Agility/);
    action("Cancel", confirm());
    assert.equal(stored().hidden, true);
    action("Reset");
    action("Reset", confirm());
    await wait(15);
    assert.ok(!stored().hidden);
    assert.equal(db.defaults.value.defaults["daena.lore:person"], preference);
    assert.doesNotMatch(manager().textContent, /saved preset is hidden/);
    assert.match(manager().textContent, /Person · Fantasy Character/);
    assert.equal(stored().components.find((c) => c.name === "Agility").value.value, 5);
    assert.equal(db.sheet.value.components.find((c) => c.name === "Agility").value.value, 9);
  }),
);

await scenario("Project preset copies use the shared value editor and never edit their source", () =>
  withProfileSetup(async ({ db, click, target, get }) => {
    click("Presets");
    await wait(10);
    const manager = () => [...target.querySelectorAll("[role=dialog]")].at(-1);
    const field = (name) => manager().querySelector('[aria-label="' + name + '"]');
    const action = (label, root = manager()) =>
      harness.flushSync(() => [...root.querySelectorAll("button")].find((b) => b.textContent.trim() === label).click());
    const fantasy = [...manager().querySelectorAll("li")].find((li) => li.textContent.includes("Fantasy Character"));
    action("Duplicate", fantasy);
    assert.equal(db.presets.length, 16);
    inputValue(field("Preset name"), "Scouts");
    inputValue(field("Point pool"), "50");
    action("Magic");
    inputValue(field("Field name"), "Arcana");
    inputValue(field("Arcana"), "8");
    inputValue(field("Maximum"), "7");
    assert.match(manager().textContent, /Arcana is above max/);
    assert.equal(field("Arcana").value, "8");
    action("Undo");
    inputValue(field("Highlight rules"), "higher", "change");
    inputValue(field("High threshold"), "8");
    inputValue(field("Low threshold"), "8");
    assert.match(manager().textContent, /non-overlapping/);
    inputValue(field("Low threshold"), "3");
    action("Weapons");
    action("Add rank");
    const ranks = manager().querySelectorAll('input[aria-label^="Rank "]');
    inputValue([...ranks].at(-1), "Mythic");
    inputValue(field("Weapons"), "Mythic", "change");
    inputValue(field("New field kind"), "derived", "change");
    action("Add field");
    await wait(1);
    inputValue(field("Field name"), "Dreamwalking");
    inputValue(field("Formula"), "Arcana * 2");
    assert.match(manager().textContent, /unknown function/);
    inputValue(field("Formula"), "");
    inputValue(field("Insert field"), "attribute-magic", "change");
    await wait(2);
    assert.equal(field("Formula").value, "{attribute-magic}");
    inputValue(field("Formula"), field("Formula").value + " * 2");
    assert.match(manager().textContent, /Result · 16/);
    action("Save preset");
    await wait(12);
    assert.equal(db.presets.length, 17, manager().textContent);
    action("Use this preset");
    await wait(10);
    assert.equal(get("Arcana").value, "8");
    assert.equal(get("Dreamwalking").textContent, "16");
    inputValue(get("Arcana"), "11");
    click("Create Profile");
    await wait(15);
    assert.equal(db.sheet.value.allocation.pool, 50);
    assert.equal(db.sheet.value.components.find((c) => c.name === "Weapons").value.value, "Mythic");
    assert.equal(db.sheet.value.components.find((c) => c.name === "Arcana").bands.high, 8);
    assert.ok(
      db.presets.find((p) => p.value.name === "Fantasy Character").value.components.some((c) => c.name === "Magic"),
    );
    db.presets.splice(
      db.presets.findIndex((p) => p.value.name === "Scouts"),
      1,
    );
    click("Save as Preset");
    await wait(15);
    inputValue(field("Preset name"), "Recovered scouts");
    action("Arcana");
    assert.equal(field("Arcana").value, "8");
    action("Save preset");
    await wait(15);
    const recovered = db.presets.find((p) => p.value.name === "Recovered scouts").value;
    assert.equal(recovered.components.find((c) => c.name === "Arcana").value.value, 8);
    assert.equal(db.sheet.value.components.find((c) => c.name === "Arcana").value.value, 11);
  }),
);

await scenario(
  "Editing one row among three same-day changes preserves later assignments, reasons and conflicts",
  async () => {
    const original = window.__TAURI_INTERNALS__,
      custom = globalThis.CustomEvent;
    globalThis.CustomEvent = window.CustomEvent;
    const score = (value) => ({ type: "number", value });
    const patch = (value, componentId = "a") => ({ componentId, value: score(value) });
    const profile = {
      schemaVersion: 1,
      components: [
        { id: "a", kind: "attribute", name: "Agility", value: score(7) },
        { id: "p", kind: "attribute", name: "Presence", value: score(3) },
      ],
    };
    const row = (id, eventId, patches) => ({
      id,
      created_at: id,
      owner_entity_id: "mira",
      revision: "1",
      collection: "profile-change",
      value: { schemaVersion: 1, date: { year: 1158 }, eventId, patches },
    });
    const rows = [
      row("3", "feast", [patch(10), patch(5, "p")]),
      row("1", undefined, [patch(4)]),
      row("2", "training", [patch(9)]),
    ];
    let moves = 1158;
    const unlinked = [];
    const writes = [];
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, args) => {
        if (cmd === "project_get_entity") return { id: args.id, name: args.id, revision: "1" };
        if (cmd === "project_list_fields")
          return [{ key: "startsAt", value: { year: args.entityId === "feast" ? moves : 1158 } }];
        const { method, payload } = args;
        if (method === "record.list")
          return payload.collection === "profile"
            ? [{ id: "profile", value: profile, revision: "1" }]
            : payload.collection === "profile-change"
              ? structuredClone(rows)
              : [];
        if (method === "record.create" && payload.collection === "profile-preset") return { ...payload, revision: "1" };
        if (method === "relationship.list")
          return [
            {
              id: "link",
              source_id: "training",
              target_id: "mira",
              relationship_type: "changes_profile",
              revision: "1",
            },
          ];
        if (method === "record.delete") {
          const index = rows.findIndex((r) => r.id === payload.id);
          assert.ok(index >= 0);
          rows.splice(index, 1);
          return;
        }
        if (method === "relationship.delete") {
          unlinked.push(payload.id);
          return;
        }
        if (method === "record.update") {
          const entry = rows.find((r) => r.id === payload.id);
          assert.ok(entry, JSON.stringify(payload));
          entry.value = payload.value;
          entry.revision = String(Number(entry.revision) + 1);
          writes.push(entry.id);
          return entry;
        }
        throw Error(method);
      },
    };
    try {
      await renderDialog(
        harness.ProfileEditor,
        { projectId: "p", entityId: "mira", entityName: "Mira", open: true },
        async (target, click) => {
          const scoreInput = () => target.querySelector('[aria-label="Agility"]');
          click("History");
          click("training");
          assert.equal(scoreInput().value, "9");
          assert.equal(target.querySelector('[aria-label="Presence"]').value, "3");
          inputValue(scoreInput(), "8");
          assert.match(target.textContent, /End of date · Agility 10/);
          click("Save 1 change");
          await wait(20);
          assert.deepEqual(writes, ["2"], target.querySelector('[role="alert"]')?.textContent);
          assert.deepEqual(rows[2].value.patches, [patch(8)]);
          assert.deepEqual(rows[0].value.patches, [patch(10), patch(5, "p")]);
          click("Edit entry");
          inputValue(target.querySelector('input[placeholder="Optional"]'), "Injury");
          click("Save reason");
          await wait(20);
          assert.equal(rows[1].value.reason, "Injury");
          assert.deepEqual(rows[1].value.patches, [patch(4)]);
          moves = 1159;
          window.dispatchEvent(
            new window.CustomEvent("daena:profile-timeline-changed", { detail: { eventId: "feast" } }),
          );
          await wait(15);
          click("Values");
          assert.equal(scoreInput().textContent, "8");
          click("History");
          click("training");
          inputValue(scoreInput(), "6");
          rows[2].revision = "3";
          rows[2].value.patches = [patch(7)];
          click("Save 1 change");
          await wait(20);
          assert.match(target.textContent, /Agility 8 → 7/);
          assert.equal(scoreInput().value, "6");
          assert.deepEqual(writes, ["2", "1"]);
          click("Back to Profile");
          harness.resolveDialog("discard");
          await wait(15);
          click("Unlink");
          assert.match(target.textContent, /manual entry already exists/);
          click("Remove entry");
          click("Confirm removal");
          assert.match(harness.dialogState.current.title, /Remove this entry/);
          harness.resolveDialog(false);
          await wait(10);
          assert.equal(rows.length, 3);
          click("Confirm removal");
          harness.resolveDialog(true);
          await wait(20);
          assert.deepEqual(
            rows.map((r) => r.id),
            ["3", "2"],
          );
          click("Unlink");
          harness.resolveDialog(true);
          await wait(20);
          assert.deepEqual(unlinked, ["link"], target.querySelector('[role="alert"]')?.textContent);
          assert.equal(rows[1].value.eventId, undefined);
          assert.equal(rows[1].value.date.year, 1158);
          assert.deepEqual(rows[0].value.patches, [patch(10), patch(5, "p")]);
        },
      );
    } finally {
      window.__TAURI_INTERNALS__ = original;
      globalThis.CustomEvent = custom;
    }
  },
);

await scenario("Profile and Wiki share dated scores, author pins and field progression", async () => {
  const original = window.__TAURI_INTERNALS__,
    custom = globalThis.CustomEvent;
  globalThis.CustomEvent = window.CustomEvent;
  const mira = { id: "mira", name: "Mira", entity_type: "daena.lore:person" };
  const score = (value) => ({ type: "number", value });
  const field = (name, value) => ({
    id: name,
    name,
    kind: "attribute",
    min: 0,
    max: 10,
    value: score(value),
    bands: { direction: "higher", low: 3, high: 8 },
  });
  const sheet = {
    id: "profile",
    revision: "1",
    value: { schemaVersion: 1, components: [field("Presence", 3), field("Agility", 7)] },
  };
  const row = (id, year, value, reason, eventId) => ({
    id,
    revision: "1",
    created_at: id,
    value: {
      schemaVersion: 1,
      date: { year },
      reason,
      eventId,
      patches: [{ componentId: "Agility", value: score(value) }],
    },
  });
  const changes = [row("2", 1160, 9, "Finished training", "training"), row("1", 1156, 4, "Injury")];
  let writes = 0;
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      if (cmd === "project_get_entity")
        return args.id === "training" ? { id: "training", name: "Apprenticeship" } : mira;
      if (cmd === "project_list_fields")
        return args.entityId === "training" ? [{ key: "startsAt", value: { year: 1158 } }] : [];
      if (cmd === "project_query_entities") return { ...optionsPage([mira]), type_counts: [], has_more: false };
      if (cmd === "project_list_documents") return [{ body: "Mira" }];
      const { method, payload } = args;
      if (method === "record.list")
        return payload.collection === "profile"
          ? [structuredClone(sheet)]
          : payload.collection === "profile-change"
            ? structuredClone(changes)
            : [];
      if (method === "record.create" && payload.collection === "profile-preset") return { ...payload, revision: "1" };
      if (method === "record.update") {
        assert.equal(payload.collection, "profile");
        sheet.value = payload.value;
        sheet.revision = "2";
        writes++;
        return sheet;
      }
      return [];
    },
  };
  try {
    await renderDialog(
      harness.ProfileEditor,
      { projectId: "p", entityId: mira.id, entityName: mira.name, open: true },
      async (target, click) => {
        const get = (name) => target.querySelector('[aria-label="' + name + '"]');
        const agility = () => target.querySelector('.measure[data-score="Agility"]');
        const inspect = () => harness.flushSync(() => agility().click());
        const summary = () => target.querySelector(".profile-card").textContent;
        assert.match(summary(), /Strengths.*Agility.*9.*Weaknesses.*Presence.*3/s);
        assert.equal(agility().querySelector(".mark").style.left, "70%");
        assert.equal(agility().querySelector("small").textContent, "+2");
        inputValue(get("Compare with"), "date", "change");
        inputValue(get("Compare since year"), "1156", "change");
        assert.equal(agility().querySelector("small").textContent, "+5");
        inspect();
        await wait(1);
        assert.match(summary(), /Strength at or above 8|strength at or above 8/);
        assert.match(summary(), /1156.*7 → 4.*Injury.*1158.*4 → 9.*Apprenticeship/s);
        assert.equal(target.querySelectorAll(".plot path").length, 2);
        click("Back to overview");
        await wait(1);
        assert.equal(document.activeElement, agility());
        click("As of");
        inputValue(get("As of year"), "1156", "change");
        await wait(5);
        assert.doesNotMatch(summary(), /Strengths/);
        inputValue(get("Compare with"), "date", "change");
        inputValue(get("Compare since year"), "1158", "change");
        assert.match(summary(), /on or before/);
        inspect();
        await wait(1);
        assert.doesNotMatch(summary(), /Finished training/);
        assert.equal(target.querySelectorAll(".plot path").length, 1);
        harness.flushSync(() => target.querySelector(".profile-card input[type=checkbox]").click());
        assert.match(summary(), /Later.*Finished training/s);
        assert.ok(target.querySelector(".plot path[stroke-dasharray]"));
        click("Starting values");
        assert.doesNotMatch(summary(), /Finished training|Injury/);
        click("Latest");
        click("Apprenticeship · Edit entry");
        assert.equal(get("Agility").value, "9");
        click("Back to Profile");
        await wait(5);
        assert.equal(writes, 0);
        inspect();
        await wait(1);
        click("Edit pin and rules");
        assert.equal(get("Field name").value, "Agility");
        inputValue(get("Author pin"), "strength", "change");
        inputValue(get("Author note"), "Sure-footed");
        click("Save this Profile");
        await wait(20);
        assert.equal(writes, 1);
        assert.equal(sheet.value.components[1].pin.note, "Sure-footed");
        assert.match(summary(), /Author pins/);
        click("Text list");
        assert.equal(get("Agility").textContent, "9");
      },
    );
    await renderDialog(
      harness.WikiView,
      { projectId: "p", manifest: harness.loreManifest, initialEntityId: "mira", onSelectEntity: () => {} },
      async (target, click) => {
        await wait(25);
        const card = () => target.querySelector(".profile-card");
        assert.match(card().textContent, /Strengths.*Agility.*9/s);
        click("Add a date");
        inputValue(target.querySelector('[aria-label="View at date year"]'), "1156", "change");
        await wait(5);
        assert.doesNotMatch(card().textContent, /Strengths/);
        harness.flushSync(() => card().querySelector('[data-source="pin"]').click());
        assert.match(card().textContent, /Sure-footed.*7 → 4.*Injury/s);
        assert.doesNotMatch(card().textContent, /Apprenticeship|Edit entry/);
        assert.equal(writes, 1);
      },
    );
  } finally {
    window.__TAURI_INTERNALS__ = original;
    globalThis.CustomEvent = custom;
  }
});

await scenario(
  "Wiki resolves archived links, refreshes names and details, and separates matches from totals",
  async () => {
    const original = window.__TAURI_INTERNALS__;
    const person = { id: "person", name: "Nora", entity_type: "daena.lore:person" };
    const port = { id: "west", name: "Bayport", entity_type: "daena.lore:place", deleted: true };
    const east = { ...port, id: "east", deleted: false };
    let note = "Western coast";
    let linked = true;
    const links = () =>
      linked
        ? [
            {
              id: "origin",
              relationship_type: "originates_from",
              source_id: person.id,
              target_id: port.id,
              metadata: JSON.stringify({ note }),
            },
          ]
        : [];
    window.__TAURI_INTERNALS__ = {
      invoke: async (cmd, args) => {
        if (cmd === "project_query_entities") {
          const { query } = args;
          const items = query.archived
            ? port.deleted
              ? [port]
              : []
            : [person, east, port].filter((e) => !e.deleted && (!query.query || e.name.includes(query.query)));
          return { ...optionsPage(items), type_counts: [], has_more: false };
        }
        if (cmd === "project_get_entity")
          return args.id === person.id ? { ...person } : port.deleted ? null : { ...port };
        if (cmd === "project_list_documents") return [{ body: "Lives in [[]](west)." }];
        if (cmd === "project_list_relationships") return links();
        return [];
      },
    };
    try {
      const props = {
        projectId: "p",
        manifest: harness.loreManifest,
        initialEntityId: "person",
        onSelectEntity: () => assert.fail("archived navigation"),
      };
      await renderDialog(harness.WikiParent, { props }, async (target, click, app) => {
        await wait(20);
        assert.match(target.textContent, /Bayport \(archived\)/);
        assert.match(target.textContent, /Western coast/);
        assert.doesNotMatch(target.textContent, /No linked pages/);
        const mention = target.querySelector(".entity-reference");
        assert.match(mention.textContent, /Bayport/);
        harness.flushSync(() => mention.click());
        assert.match(target.textContent, /restored in Project/);
        port.deleted = false;
        note = "Inland coast";
        app.refresh();
        await wait(20);
        assert.match(target.textContent, /Inland coast/);
        assert.doesNotMatch(target.textContent, /Western coast|\(archived\)/);
        const input = target.querySelector('input[placeholder="Search the knowledge base"]');
        inputValue(input, "Bayport");
        await wait(230);
        assert.match(target.textContent, /#east/);
        assert.match(target.textContent, /#west/);
        port.name = "Harbor";
        linked = false;
        app.refresh();
        await wait(20);
        assert.equal(target.querySelector(".entity-reference").textContent.trim(), "Harbor");
        assert.doesNotMatch(target.textContent, /Inland coast/);
      });
      // The host qualifies the packaged manifest's local IDs before mounting Wiki.
      const manifest = structuredClone(harness.loreManifest);
      for (const schema of manifest.schemas)
        for (const type of schema.entityTypes) type.id = manifest.id + ":" + type.id;
      const index = { ...props, manifest, projectEntries: [person, east, port], initialEntityId: null };
      await renderDialog(harness.WikiView, index, async (target) => {
        inputValue(target.querySelector('input[placeholder="Search the knowledge base"]'), "Qyx");
        await wait(230);
        assert.match(target.textContent, /0 matches · 3 published pages/);
        assert.match(target.textContent, /No matching pages/);
        assert.doesNotMatch(target.textContent, /No wiki pages yet/);
      });
    } finally {
      window.__TAURI_INTERNALS__ = original;
    }
  },
);

await scenario("a rejected pin cannot submit its previous coordinates", async () => {
  const original = window.__TAURI_INTERNALS__;
  const edits = [];
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd) => {
      if (cmd === "project_query_entities")
        return { items: [{ id: "place", name: "Stonebridge", entity_type: "daena.lore:place" }] };
      if (cmd === "module_list_manifests" || cmd === "project_map_location_projection") return [];
      throw Error("Unexpected " + cmd);
    },
  };
  try {
    await renderDialog(
      harness.MapLocationLinkPanel,
      {
        mapId: "map",
        anchor: { kind: "point", point: [0.342, 0.553] },
        linkEdits: [],
        changeLocation: async (id, value) => edits.push([id, value]),
        onclose() {},
        onresnap() {},
      },
      async (target, click) => {
        const [x, y] = target.querySelectorAll('input[type="number"]');
        inputValue(x, "1.5");
        inputValue(y, "-0.5");
        click("Apply coordinates");
        click("Link entity");
        assert.match(target.textContent, /between 0 and 1/);
        assert.equal(edits.length, 0);
        click("Reset coordinates");
        assert.equal(x.value, "0.342");
        inputValue(x, "0.4");
        click("Apply coordinates");
        click("Link entity");
        await wait(0);
        assert.equal(edits.length, 1);
        assert.deepEqual(edits[0][1].anchor.point, [0.4, 0.553]);
      },
    );
  } finally {
    window.__TAURI_INTERNALS__ = original;
  }
});
await scenario("Find Place leaves invalid bounds and previous results visible", async () => {
  const calls = [];
  await renderDialog(
    harness.FindPlacePanel,
    {
      variant: "studio",
      result: { candidateCount: 0, candidates: [], matchedCells: 56826 },
      onsearch: (query) => calls.push(query),
      onselect() {},
      onpin() {},
      onclear() {},
    },
    async (target, click) => {
      const outer = target.querySelector("details.block");
      outer.open = true;
      click("Warm wet lowland");
      click("Search with filters");
      assert.equal(calls.length, 1);
      outer.open = true;
      const exact = outer.querySelector("details.advanced");
      exact.open = true;
      const min = exact.querySelector("input");
      inputValue(min, "900");
      click("Search with filters");
      assert.equal(calls.length, 1);
      assert.ok(outer.open && exact.open);
      assert.match(target.textContent, /Altitude minimum cannot exceed maximum/);
      assert.match(target.textContent, /Previous search/);
      assert.match(target.textContent, /56,826/);
      inputValue(min, "50");
      click("Search with filters");
      assert.equal(calls[1].altitudeMMin, 50);
    },
  );
});
await scenario("a sound save keeps a separate pending phonology draft", async () => {
  const saved = [];
  let leave;
  await renderDialog(
    harness.Sounds,
    {
      context: {
        records: {
          list: async () => [],
          create: async (key, owner, value) => {
            saved.push([key, value]);
            return { id: key, value, revision: "r" };
          },
        },
      },
      selectedLanguage: { id: "lang" },
      active: true,
      registerLeaveGuard: (fn) => (leave = fn),
      setMutationActive() {},
    },
    async (target, click) => {
      inputValue(target.querySelector('[name="phonotactics"]'), "No final clusters");
      assert.equal(target.querySelectorAll('[data-guide="language-add-sound"]').length, 1);
      click("Add first sound");
      inputValue(target.querySelector('[name="symbol"]'), "sh");
      click("Save sound");
      await wait(5);
      assert.equal(saved[0][0], "phonemes");
      assert.equal(target.querySelector('[name="phonotactics"]').value, "No final clusters");
      await renderDialog(harness.LanguageConfirm, {}, async (dialog, respond) => {
        const pending = leave();
        await wait(0);
        assert.match(dialog.textContent, /unsaved sound/);
        respond("Cancel");
        assert.equal(await pending, false);
      });
      click("Save sound notes");
      await wait(5);
      assert.equal(saved[1][1].phonotactics, "No final clusters");
    },
  );
});
await scenario("case presets reset and canceled pronoun removal restores the native checkbox", async () => {
  await renderDialog(
    harness.GrammarTest,
    { initial: { systemId: "nouns.case", config: { cases: [] } } },
    async (target) => {
      for (const name of ["nominative", "nominative", "accusative", "accusative"]) {
        const menu = target.querySelector('[aria-label="Add a case"]');
        inputValue(menu, name, "change");
        assert.equal(menu.value, "");
        const row = target.querySelector('[name="name"]');
        assert.equal(row.value.toLowerCase(), name);
        harness.flushSync(() => target.querySelector('[aria-label^="Remove "]').click());
        await wait(0);
        assert.equal(target.querySelector('[name="name"]'), null);
      }
    },
  );
  const axes = [
    { id: "person", label: "Person", values: [{ id: "person-1", label: "1st" }] },
    {
      id: "number",
      label: "Number",
      values: [
        { id: "number-sg", label: "Singular" },
        { id: "number-pl", label: "Plural" },
      ],
    },
  ];
  const cells = axes[1].values.map((v, i) => ({
    id: v.id,
    coordinates: { person: "person-1", number: v.id },
    form: i ? "min" : "mi",
    state: "form",
  }));
  await renderDialog(
    harness.GrammarTest,
    { initial: { systemId: "pronouns.personal", config: { axes, cells } } },
    async (target) => {
      const plural = target.querySelector('input[value="number-pl"]');
      assert.ok(plural.checked);
      plural.click();
      await wait(0);
      assert.ok(plural.checked);
      assert.ok([...target.querySelectorAll("input")].some((el) => el.value === "min"));
    },
  );
});
await scenario("Tree edits the original membership and can cancel or dismiss it", async () => {
  const calls = [];
  const context = { module: {}, relationships: { update: async (input, options) => calls.push([input, options]) } };
  await renderDialog(
    harness.FamilyMembershipDialog,
    {
      context,
      houseId: "h",
      houseName: "Blue",
      editing: { id: "edge", personName: "Ari", role: "head", revision: "r", personId: "ari" },
      onClose: () => calls.push("closed"),
      onSaved: () => calls.push("saved"),
    },
    async (target, click) => {
      click("Cancel");
      inputValue(target.querySelector("select"), "founder", "change");
      click("Save");
      await wait(5);
      assert.equal(calls[0], "closed");
      assert.equal(calls[1][0].metadata.role, "founder");
      assert.equal(calls[1][1].expectedRevision, "r");
      assert.deepEqual(calls.slice(2), ["saved", "closed"]);
      target
        .querySelector('[role="dialog"]')
        .dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
      assert.equal(calls.length, 5);
    },
  );
});
await scenario("Tree retries a partial creation with entity-only reads and one new person", async () => {
  let creates = 0;
  const attempts = [];
  const context = {
    entities: {
      create: async () => {
        creates++;
        return { id: "ari", name: "Ari", revision: "r" };
      },
      getMany: async (ids) => ids.map((id) => ({ id, revision: "latest" })),
    },
    relationships: {
      create: async (input, options) => {
        attempts.push([input, options]);
        if (attempts.length === 1) throw Error("temporary failure");
        return { id: "edge" };
      },
    },
  };
  let linkedPerson;
  let closed = false;
  await renderDialog(
    harness.FamilyMemberDialog,
    {
      context,
      currentId: "bo",
      currentName: "Bo",
      currentRevision: "old",
      excludeIds: [],
      role: "parent",
      onLinked(_, person) {
        linkedPerson = person;
      },
      onCreatedPerson() {},
      onOpenEntity() {},
      onClose() {
        closed = true;
      },
    },
    async (target, click) => {
      click("Create person");
      inputValue(target.querySelector("label input"), "Ari");
      click("Create and link");
      await wait(5);
      assert.match(target.textContent, /temporary failure/);
      assert.equal(closed, false);
      click("Retry relationship");
      await wait(5);
      assert.equal(closed, true);
      assert.equal(linkedPerson.id, "ari");
      assert.equal(creates, 1);
      assert.equal(attempts.length, 2);
      assert.equal(attempts[1][0].sourceId, "ari");
      assert.equal(attempts[1][1].expectedRevision, "latest");
      assert.equal(attempts[0][1].requestId, attempts[1][1].requestId);
    },
  );
});

await scenario("Lexicon debounces the latest search and homonym filters", async () => {
  const words = ["wave", "moon", "sing"].map((gloss, i) => ({
    id: String(i),
    value: { lemma: i === 2 ? "tori" : "nara", meanings: [gloss] },
  }));
  const queries = [];
  await renderDialog(
    harness.Lexicon,
    {
      context: {
        records: {
          list: async (key, owner, query) => {
            if (key !== "lexemes") return [];
            queries.push(query);
            return words.filter(
              ({ value }) =>
                (!query.homonymsOnly || value.lemma === "nara") &&
                (!query.query || [value.lemma, ...value.meanings].includes(query.query)),
            );
          },
        },
      },
      selectedLanguage: { id: "lang" },
      active: true,
      pendingLexemeId: null,
      onPendingLexemeHandled() {},
      registerLeaveGuard() {},
      setMutationActive() {},
    },
    async (target) => {
      const search = target.querySelector('[name="search"]');
      const results = () => Array.from(target.querySelectorAll(".lexeme-meaning"), (n) => n.textContent);
      assert.deepEqual(results(), ["wave", "moon", "sing"]);
      for (const [text, expected] of [
        ["wave", ["wave"]],
        ["zzz", []],
        ["tori", ["sing"]],
        ["", ["wave", "moon", "sing"]],
      ]) {
        search.value = text;
        search.dispatchEvent(new window.Event("input", { bubbles: true }));
        await wait(240);
        assert.deepEqual(results(), expected);
      }
      target.querySelector('input[type="checkbox"]').click();
      await wait(240);
      assert.deepEqual(results(), ["wave", "moon"]);
      assert.equal(queries.length, 6);
    },
  );
});

await scenario("Lexicon checks every row and local paradigm before confirming an import", async () => {
  const created = [];
  const exports = [];
  const paradigms = Array.from({ length: 101 }, (_, i) => ({ id: "p" + i, value: { name: "Rule " + i, slots: [] } }));
  await renderDialog(harness.LanguageConfirm, {}, async (dialog, respond) => {
    await renderDialog(
      harness.Lexicon,
      {
        context: {
          records: {
            list: async (key, owner, { offset = 0, limit }) =>
              key === "paradigms" ? paradigms.slice(offset, offset + limit) : [],
            create: async (key, owner, value) => created.push(value),
          },
        },
        selectedLanguage: { id: "lang", name: "Inlet" },
        active: true,
        pendingLexemeId: null,
        onPendingLexemeHandled() {},
        registerLeaveGuard() {},
        setMutationActive() {},
        requestExport: async (owner) => exports.push(owner),
      },
      async (target, click) => {
        const input = target.querySelector('input[type="file"]');
        async function choose(lexemes) {
          Object.defineProperty(input, "files", {
            configurable: true,
            value: [{ text: async () => JSON.stringify({ lexemes }) }],
          });
          input.dispatchEvent(new window.Event("change", { bubbles: true }));
          await wait(0);
        }
        const local = { lemma: "tori", paradigmId: "p100" };
        await choose([local, {}, { lemma: "x".repeat(501) }]);
        assert.match(target.textContent, /Row 2 needs a lemma.*Row 3 exceeds/);
        assert.equal(dialog.querySelector('[role="alertdialog"]'), null);
        const words = [local, { lemma: "nara", paradigmId: "gone" }];
        await choose(words);
        assert.match(dialog.textContent, /1 word refers to unavailable paradigms or slots .*rows 2/);
        respond("Cancel");
        await wait(0);
        assert.deepEqual(created, []);
        await choose(words);
        respond("Confirm");
        await wait(0);
        assert.deepEqual(
          created.map((word) => [word.lemma, word.paradigmId]),
          [
            ["tori", "p100"],
            ["nara", undefined],
          ],
        );
        click("Export JSON");
        assert.deepEqual(exports, ["lang"]);
      },
    );
  });
});

await scenario("correcting a blank lemma clears the error before resubmission", async () => {
  await renderDialog(
    harness.Lexicon,
    {
      context: { records: { list: async () => [] } },
      selectedLanguage: { id: "lang" },
      active: true,
      pendingLexemeId: null,
      onPendingLexemeHandled: () => {},
      registerLeaveGuard: () => {},
      setMutationActive: () => {},
    },
    async (target, click) => {
      click("Add word");
      click("Save word");
      await wait(0);
      assert.match(target.textContent, /Lemma is required/);
      const lemma = target.querySelector('input[name="lemma"]');
      assert.ok(lemma.required && document.activeElement === lemma);
      assert.equal(lemma.getAttribute("aria-invalid"), "true");
      const message = document.getElementById(lemma.getAttribute("aria-describedby"));
      assert.ok(lemma.parentElement.contains(message));
      assert.match(message.textContent, /Lemma is required/);
      lemma.value = "nara";
      harness.flushSync(() => lemma.dispatchEvent(new window.Event("input", { bubbles: true })));
      assert.doesNotMatch(target.textContent, /Lemma is required/);
    },
  );
});

await scenario("House membership requires an explicit keyboard or pointer selection", async () => {
  for (const method of ["keyboard", "pointer"]) {
    const context = {
      module: {},
      entities: {
        query: async () => ({
          items: [{ id: "m", name: "Mira", revision: "r" }],
          offset: 0,
          total: 1,
          limit: 10,
          hasMore: false,
        }),
      },
    };
    await renderDialog(
      harness.FamilyMembershipDialog,
      { context, houseId: "h", houseName: "Westwind", onSaved: () => {}, onClose: () => {} },
      async (target, click) => {
        const submit = target.querySelector(".primary-button");
        assert.ok(submit.disabled);
        const input = target.querySelector('[aria-label="Search people to add"]');
        input.focus();
        input.value = "Mira";
        input.dispatchEvent(new window.Event("input", { bubbles: true }));
        await wait(300);
        const row = target.querySelector('[role="option"]');
        assert.equal(input.getAttribute("aria-activedescendant"), row.id);
        assert.equal(row.getAttribute("aria-selected"), "false");
        assert.ok(submit.disabled);
        if (method === "keyboard")
          input.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
        else
          target
            .querySelector('[role="option"]')
            .dispatchEvent(new window.PointerEvent("pointerdown", { bubbles: true }));
        harness.flushSync();
        assert.equal(row.getAttribute("aria-selected"), "true");
        assert.ok(!submit.disabled);
        assert.match(target.textContent, /Selected: Mira/);
        assert.doesNotMatch(target.textContent, /Choose a person to add/);
      },
    );
  }
});

await scenario("a single isolated House member is on the first canvas frame", async () => {
  const person = { id: "m", name: "Mira", secondaryLabel: "" };
  const layout = {
    generation: 1,
    nodes: [{ id: "m", kind: "person", personId: "m", x: 0, y: 0, width: 180, height: 90 }],
    edges: [],
  };
  const noop = () => {};
  await renderDialog(
    harness.TreeCanvas,
    {
      layout,
      people: new Map([["m", person]]),
      rootId: "house",
      selectedPersonId: null,
      hiddenByPerson: new Map(),
      expandedByPerson: new Map(),
      onSelectPerson: noop,
      onSelectRelationship: noop,
      onMakeRoot: noop,
      onToggleBranch: noop,
      onAddUnionChild: noop,
      onLinkPartners: noop,
    },
    (target) => {
      assert.ok(target.querySelector('[data-person-id="m"]'), target.textContent);
    },
  );
});

const contexts = {};
for (const [parentKind, mountParent] of [
  ["runes parent", harness.mountRunesParent],
  ["legacy parent", harness.mountLegacyParent],
]) {
  await scenario(`${parentKind}: destroying a focused editor does not throw or call onChange`, async () => {
    const { pm, editor, handle } = mountEditor(mountParent);
    pm.focus();
    editor.commands.insertContent("Pending text");
    harness.flushSync(() => handle.setShown(false));
    contexts.removal = blurContexts[0];
    assert.deepEqual(records, [], "onChange is not called during teardown");
    await wait(DEBOUNCE_WAIT_MS);
    assert.deepEqual(records, [], "onChange is not called after teardown");
    assert.equal(blurContexts.length, 1, "the removal dispatches one blur");
    assert.equal(contexts.removal, true, "the removal blur runs inside a reactive update");
  });

  await scenario(`${parentKind}: destroying an unfocused editor does not call onChange`, async () => {
    const { editor, handle } = mountEditor(mountParent);
    editor.commands.insertContent("Unfocused text");
    harness.flushSync(() => handle.setShown(false));
    await wait(DEBOUNCE_WAIT_MS);
    assert.deepEqual(records, []);
  });

  await scenario(`${parentKind}: a parent flush before unmount delivers the pending edit once`, async () => {
    const { editor, handle } = mountEditor(mountParent);
    editor.commands.insertContent("Flushed text");
    assert.deepEqual(records, [], "the edit is still inside the debounce window");
    handle.flushEditor();
    assert.equal(records.length, 1, "flushPendingChanges delivers synchronously");
    harness.flushSync(() => handle.setShown(false));
    await wait(DEBOUNCE_WAIT_MS);
    assert.equal(records.length, 1, "unmounting afterwards does not deliver it again");
    assert.equal(records[0].entityId, "A");
    assert.match(records[0].value, /Flushed text/);
  });

  await scenario(`${parentKind}: a normal blur delivers the pending edit synchronously once`, async () => {
    const { pm, editor, handle } = mountEditor(mountParent);
    pm.focus();
    editor.commands.insertContent("Blur text");
    pm.blur();
    contexts.plainEvent = blurContexts[0];
    assert.equal(records.length, 1, "blur delivers the edit before returning");
    assert.match(records[0].value, /Blur text/);
    assert.equal(contexts.plainEvent, false, "a plain DOM event handler is outside any reactive update");
    harness.flushSync(() => handle.setShown(false));
    await wait(DEBOUNCE_WAIT_MS);
    assert.equal(records.length, 1, "destroying afterwards does not deliver it again");
  });

  await scenario(`${parentKind}: switching the entity key with a pending edit does not write it to B`, async () => {
    const { pm, editor, handle } = mountEditor(mountParent);
    pm.focus();
    editor.commands.insertContent("A text");
    harness.flushSync(() => handle.setEntity("B"));
    await wait(DEBOUNCE_WAIT_MS);
    assert.deepEqual(records, [], "A's pending text is not delivered as B's (or anyone's) edit");
  });

  await scenario(
    `${parentKind}: flushing before an entity switch records A's text once and nothing for B`,
    async () => {
      const { pm, editor, handle } = mountEditor(mountParent);
      pm.focus();
      editor.commands.insertContent("A text");
      handle.flushEditor();
      harness.flushSync(() => handle.setEntity("B"));
      await wait(DEBOUNCE_WAIT_MS);
      assert.equal(records.length, 1, "exactly one delivery");
      assert.equal(records[0].entityId, "A");
      assert.match(records[0].value, /A text/);
    },
  );
}

// Entity search: an editor with no searchEntities prop searches through the installed host, as the Language panes do.
const hostSearches = [];
const explicitSearches = [];
const searchPage = (name, limit) => ({
  items: [{ id: "e-2", name, entityType: null, deleted: false, revision: "r2" }],
  total: 1,
  offset: 0,
  limit,
  hasMore: false,
});
const hostWithSearch = (searchEntities) => ({
  readAssetBytesByPath: async () => null,
  getAssetByPath: async () => null,
  openExternal: async () => {},
  openEntity: null,
  assets: null,
  searchEntities,
  resolveEntityNames: null,
});
const mentionMenuText = () => document.querySelector(".entity-mention-menu")?.textContent ?? "";

function mountSearchEditor(props) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const app = harness.mountEntitySearchParent(container, props);
  hosts.push({
    setShown(next) {
      if (!next) harness.unmount(app);
    },
  });
  harness.flushSync();
  const pm = container.querySelector(".ProseMirror");
  assert.ok(pm?.editor, "RichTextEditor mounts without a host or search prop");
  // Focused, as a user typing is: an unfocused editor is re-synced from its value prop on every update.
  pm.focus();
  return { editor: pm.editor };
}

await scenario("entity search: without a searchEntities prop the installed host searches", async () => {
  hostSearches.length = 0;
  harness.setDefaultEditorHost(
    hostWithSearch(async (query) => {
      hostSearches.push(query);
      return searchPage("Kalen", query.limit);
    }),
  );
  const { editor } = mountSearchEditor({ entityId: "lang-1" });
  editor.commands.insertContent("@Ka");
  await wait(200);
  assert.equal(hostSearches.length, 1, "the host's search runs once for the mention");
  assert.equal(hostSearches[0].text, "Ka");
  assert.deepEqual(hostSearches[0].excludeIds, ["lang-1"], "the editing entity is excluded");
  assert.match(mentionMenuText(), /Kalen/, "the host's result is listed in the mention menu");
});

await scenario("entity search: an explicit searchEntities prop wins over the host's search", async () => {
  hostSearches.length = 0;
  explicitSearches.length = 0;
  harness.setDefaultEditorHost(
    hostWithSearch(async (query) => {
      hostSearches.push(query);
      return searchPage("Host", query.limit);
    }),
  );
  const { editor } = mountSearchEditor({
    explicitSearch: async (query) => {
      explicitSearches.push(query);
      return searchPage("Explicit", query.limit);
    },
  });
  editor.commands.insertContent("@Ex");
  await wait(200);
  assert.equal(explicitSearches.length, 1, "the prop's search runs");
  assert.deepEqual(hostSearches, [], "the host's search is not used while the prop is passed");
  assert.match(mentionMenuText(), /Explicit/);
});

await scenario("entity search: with no host and no prop a mention lists nothing and does not throw", async () => {
  harness.setDefaultEditorHost(null);
  const { editor } = mountSearchEditor({});
  editor.commands.insertContent("@Ka");
  await wait(200);
  assert.match(mentionMenuText(), /No matching entities/, "the empty fallback answers the search");
});

// Entity references: the popover offers Open when the host can open entities, and Cmd/Ctrl+click opens directly.
const openedEntities = [];
const referenceValue = "See [[Ardashir]](e-9) here.";
const hostWithOpen = (openEntity) => ({
  readAssetBytesByPath: async () => null,
  getAssetByPath: async () => null,
  openExternal: async () => {},
  openEntity,
  assets: null,
  searchEntities: null,
  resolveEntityNames: null,
});

function mountReferenceEditor(props = {}) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const app = harness.mountEntitySearchParent(container, { initialValue: referenceValue, ...props });
  hosts.push({
    setShown(next) {
      if (!next) harness.unmount(app);
    },
  });
  harness.flushSync();
  const pm = container.querySelector(".ProseMirror");
  assert.ok(pm?.editor, "RichTextEditor mounts with an entity reference");
  return { container, editor: pm.editor, anchor: pm.querySelector("a[data-entity-id]") };
}

await scenario("explicit mention after punctuation offers namesakes with notes", async () => {
  const { container, editor } = mountReferenceEditor({
    initialValue: "Look for:",
    explicitSearch: async () => ({
      items: ["Captain", "Keeper"].map((context) => ({ id: context, name: "Mira Vale", context })),
      total: 2,
      limit: 8,
      offset: 0,
      hasMore: false,
    }),
  });
  editor.view.dom.focus();
  editor.commands.setTextSelection("Look for:".length + 1);
  container.querySelector('[aria-label="Link to lore entry"]').click();
  editor.commands.insertContent("Mira");
  await wait(160);
  assert.match(mentionMenuText(), /Captain/);
  assert.match(mentionMenuText(), /Keeper/);
  container.querySelector('[data-mention-index="1"]').click();
  assert.equal(container.querySelector('a[data-entity-id="Keeper"]').textContent, "Mira Vale");
});

await scenario("Replace All preserves references and explains the remaining match", async () => {
  const { container } = mountReferenceEditor({
    initialValue: "Mira and [[]](e-7)",
    entities: [{ id: "e-7", name: "Mira Vale", deleted: false }],
  });
  const click = (label) => harness.flushSync(() => container.querySelector('[aria-label="' + label + '"]').click());
  click("Find and replace");
  if (!container.querySelector("input[aria-label=Replace]")) click("Toggle replace");
  for (const [label, text] of [
    ["Find", "Mira"],
    ["Replace", "Tara"],
  ]) {
    const input = container.querySelector("input[aria-label=" + label + "]");
    input.value = text;
    harness.flushSync(() => input.dispatchEvent(new window.Event("input", { bubbles: true })));
    await wait(0);
  }
  const [replace, all] = container.querySelectorAll(".replace-row .search-action");
  assert.equal(container.querySelector(".search-count").textContent, "1/2");
  click("Next match");
  assert.equal(replace.disabled, true);
  assert.equal(all.disabled, false);
  harness.flushSync(() => all.click());
  assert.equal(container.querySelector(".ProseMirror").textContent, "Tara and Mira Vale");
  assert.equal(all.disabled, true);
  assert.match(container.textContent, /1 linked match skipped/);
});

function hoverReference(anchor) {
  anchor.dispatchEvent(new window.MouseEvent("mouseover", { bubbles: true }));
  harness.flushSync();
}

await scenario("entity reference: hovering offers Open before Edit, and Open opens the referenced id", async () => {
  openedEntities.length = 0;
  harness.setDefaultEditorHost(hostWithOpen((entityId) => openedEntities.push(entityId)));
  const { container, anchor } = mountReferenceEditor();
  assert.equal(anchor?.dataset.entityId, "e-9", "the reference renders with its entity id");
  hoverReference(anchor);
  const open = container.querySelector(".entity-reference-open");
  const edit = container.querySelector(".entity-reference-edit");
  assert.equal(open?.textContent, "Open", "the popover offers Open");
  assert.equal(edit?.textContent, "Edit reference", "Edit reference stays in the popover");
  assert.equal(open.nextElementSibling?.textContent, "Open in new tab", "Open in new tab sits beside Open");
  assert.equal(open.nextElementSibling?.nextElementSibling, edit, "Edit follows Open in new tab");
  open.dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
  assert.deepEqual(openedEntities, ["e-9"], "the host opens the referenced entity once");
  harness.flushSync();
  assert.equal(container.querySelector(".entity-reference-edit"), null, "the popover closes after Open");
});

await scenario("entity reference: without openEntity on the host the popover keeps only Edit", async () => {
  harness.setDefaultEditorHost(hostWithOpen(null));
  const { container, anchor } = mountReferenceEditor();
  hoverReference(anchor);
  assert.equal(container.querySelector(".entity-reference-open"), null, "no Open action without openEntity");
  assert.equal(container.querySelector(".entity-reference-edit")?.textContent, "Edit reference");
});

await scenario("entity reference: Cmd or Ctrl+click opens the entity without showing the popover", async () => {
  openedEntities.length = 0;
  harness.setDefaultEditorHost(hostWithOpen((entityId) => openedEntities.push(entityId)));
  const { container, editor, anchor } = mountReferenceEditor();
  for (const modifiers of [{ metaKey: true }, { ctrlKey: true }]) {
    const click = new window.MouseEvent("click", { bubbles: true, ...modifiers });
    anchor.dispatchEvent(click);
    const handled = editor.view.someProp("handleClick", (handleClick) =>
      handleClick(editor.view, editor.view.posAtDOM(anchor, 0), click),
    );
    assert.equal(handled, true, "the editor handles the modified click");
  }
  assert.deepEqual(openedEntities, ["e-9", "e-9"], "each modified click opens the entity");
  assert.equal(container.querySelector(".entity-reference-edit"), null, "no popover after a modified click");
});

await scenario("entity reference: a plain click shows the popover and does not open the entity", async () => {
  openedEntities.length = 0;
  harness.setDefaultEditorHost(hostWithOpen((entityId) => openedEntities.push(entityId)));
  const { container, editor, anchor } = mountReferenceEditor();
  const click = new window.MouseEvent("click", { bubbles: true });
  anchor.dispatchEvent(click);
  const handled = editor.view.someProp("handleClick", (handleClick) =>
    handleClick(editor.view, editor.view.posAtDOM(anchor, 0), click),
  );
  harness.flushSync();
  assert.equal(handled, true, "the editor handles the click");
  assert.deepEqual(openedEntities, [], "a plain click does not open the entity");
  assert.equal(container.querySelector(".entity-reference-edit")?.textContent, "Edit reference");
  assert.equal(container.querySelector(".entity-reference-open")?.textContent, "Open");
});
// Unlabelled references ([[]](id)) take their name from the host when the entities prop does not list the entity.
const POPOVER_GRACE_WAIT_MS = 300; // longer than the popover's grace period, so a scheduled close has run
const resolvedBatches = [];
const unlabelledValue = "Meet [[]](e-7) here.";
const hostWithNames = (resolveEntityNames) => ({
  readAssetBytesByPath: async () => null,
  getAssetByPath: async () => null,
  openExternal: async () => {},
  openEntity: null,
  assets: null,
  searchEntities: null,
  resolveEntityNames,
});
const referenceLabel = (container, entityId) => container.querySelector(`a[data-entity-id="${entityId}"]`)?.textContent;

await scenario("editor HTML export creates no image in the live document", async () => {
  harness.setDefaultEditorHost(hostWithNames(async () => ({})));
  const { editor } = mountReferenceEditor({ initialValue: "Before ![map](assets/images/map.png) after.\n" });
  const created = [];
  const createElement = document.createElement;
  document.createElement = function (tagName, options) {
    created.push(String(tagName).toLowerCase());
    return createElement.call(this, tagName, options);
  };
  let exported;
  let viaGetHtml;
  try {
    exported = harness.editorHtml(editor);
    assert.ok(!created.includes("img"), "no <img> is created in the live document, so nothing is fetched");
    viaGetHtml = editor.getHTML();
    assert.ok(created.includes("img"), "getHTML() does create one there, which is what fetched assets/... paths");
  } finally {
    document.createElement = createElement;
  }
  assert.equal(exported, viaGetHtml, "the export matches getHTML");
  assert.ok(exported.includes('src="assets/images/map.png"'), "the asset path is kept for saving");
});

await scenario("unlabelled entity reference: with no entities prop the host supplies the name", async () => {
  resolvedBatches.length = 0;
  harness.setDefaultEditorHost(
    hostWithNames(async (ids) => {
      resolvedBatches.push(ids);
      return { "e-7": "Ardashir" };
    }),
  );
  const { container, editor } = mountReferenceEditor({ initialValue: unlabelledValue });
  assert.ok(container.querySelector('a[data-entity-id="e-7"]'), "the reference is kept while its name is pending");
  await wait(20);
  assert.equal(referenceLabel(container, "e-7"), "Ardashir", "the host's name is the label");
  assert.deepEqual(resolvedBatches, [["e-7"]], "the host is asked once for the id");
  assert.equal(
    harness.markdownFromEditorHtml(editor.getHTML()),
    "Meet [[]](e-7) here.\n",
    "the reference saves back unlabelled",
  );
  editor.commands.insertContent("x");
  await wait(20);
  assert.deepEqual(resolvedBatches, [["e-7"]], "later edits do not ask the host again");
});

await scenario("unlabelled entity reference: a name in the entities prop wins and the host is not asked", async () => {
  resolvedBatches.length = 0;
  harness.setDefaultEditorHost(
    hostWithNames(async (ids) => {
      resolvedBatches.push(ids);
      return { "e-7": "Host name" };
    }),
  );
  const { container } = mountReferenceEditor({
    initialValue: unlabelledValue,
    entities: [{ id: "e-7", name: "Listed name", entity_type: null, deleted: false, revision: "r7" }],
  });
  await wait(20);
  assert.equal(referenceLabel(container, "e-7"), "Listed name", "the entities prop names the reference");
  assert.deepEqual(resolvedBatches, [], "ids the entities prop lists are not asked of the host");
});

await scenario(
  "unlabelled entity reference: a failed host lookup keeps the reference without exposing its id",
  async () => {
    harness.setDefaultEditorHost(
      hostWithNames(async () => {
        throw new Error("broker unavailable");
      }),
    );
    const { container, editor } = mountReferenceEditor({ initialValue: unlabelledValue });
    await wait(20);
    assert.equal(referenceLabel(container, "e-7"), "Missing entity", "the id stays out of the prose");
    assert.equal(
      harness.markdownFromEditorHtml(editor.getHTML()),
      "Meet [[]](e-7) here.\n",
      "the reference is not dropped from the document",
    );
  },
);

// The reference popover closes on scroll and resize, when the pointer leaves the link and the popover, and when
// focus leaves the editor and the popover. Keyboard focus inside the popover keeps it open.
const popoverOf = (container) => container.querySelector(".entity-reference-popover");
function leaveReference(anchor, relatedTarget = null) {
  anchor.dispatchEvent(new window.MouseEvent("mouseout", { bubbles: true, relatedTarget }));
  harness.flushSync();
}

await scenario("entity reference popover: a scroll inside the page closes it", async () => {
  harness.setDefaultEditorHost(hostWithOpen(() => {}));
  const { container, anchor } = mountReferenceEditor();
  hoverReference(anchor);
  assert.ok(popoverOf(container), "hovering shows the popover");
  container.querySelector(".editor-content").dispatchEvent(new window.Event("scroll"));
  harness.flushSync();
  assert.ok(!popoverOf(container), "a scroll of an ancestor closes it");
});

await scenario("entity reference popover: a window scroll or resize closes it", async () => {
  harness.setDefaultEditorHost(hostWithOpen(() => {}));
  const { container, anchor } = mountReferenceEditor();
  hoverReference(anchor);
  window.dispatchEvent(new window.Event("scroll"));
  harness.flushSync();
  assert.ok(!popoverOf(container), "a window scroll closes it");
  hoverReference(anchor);
  window.dispatchEvent(new window.Event("resize"));
  harness.flushSync();
  assert.ok(!popoverOf(container), "a window resize closes it");
});

await scenario(
  "entity reference popover: it closes after the pointer leaves the link, once the grace period ends",
  async () => {
    harness.setDefaultEditorHost(hostWithOpen(() => {}));
    const { container, anchor } = mountReferenceEditor();
    hoverReference(anchor);
    leaveReference(anchor);
    await wait(50);
    harness.flushSync();
    assert.ok(popoverOf(container), "the grace period keeps it open at first");
    await wait(POPOVER_GRACE_WAIT_MS);
    harness.flushSync();
    assert.ok(!popoverOf(container), "it closes after the grace period");
  },
);

await scenario(
  "entity reference popover: the pointer can cross into the popover and closes when it leaves",
  async () => {
    harness.setDefaultEditorHost(hostWithOpen(() => {}));
    const { container, anchor } = mountReferenceEditor();
    hoverReference(anchor);
    const popover = popoverOf(container);
    leaveReference(anchor, popover);
    await wait(50);
    popover.dispatchEvent(new window.MouseEvent("mouseenter"));
    await wait(POPOVER_GRACE_WAIT_MS);
    harness.flushSync();
    assert.ok(popoverOf(container) === popover, "it stays open while the pointer is on it");
    popover.dispatchEvent(new window.MouseEvent("mouseleave"));
    await wait(POPOVER_GRACE_WAIT_MS);
    harness.flushSync();
    assert.ok(!popoverOf(container), "it closes once the pointer leaves it");
  },
);

await scenario("entity reference popover: returning to the link inside the grace period keeps it open", async () => {
  harness.setDefaultEditorHost(hostWithOpen(() => {}));
  const { container, anchor } = mountReferenceEditor();
  hoverReference(anchor);
  leaveReference(anchor);
  hoverReference(anchor);
  await wait(POPOVER_GRACE_WAIT_MS);
  harness.flushSync();
  assert.ok(popoverOf(container), "the pending close is cancelled by the return");
});

await scenario(
  "entity reference popover: Tab from the editor into its buttons keeps it open, focus leaving closes it",
  async () => {
    harness.setDefaultEditorHost(hostWithOpen(() => {}));
    const { container, editor, anchor } = mountReferenceEditor();
    const pm = container.querySelector(".ProseMirror");
    pm.focus();
    editor.commands.setTextSelection(editor.view.posAtDOM(anchor, 0) + 1);
    harness.flushSync();
    const open = container.querySelector(".entity-reference-open");
    assert.ok(open, "a focused caret on the reference shows the popover");
    open.focus();
    harness.flushSync();
    assert.ok(popoverOf(container), "moving focus into the popover keeps it open");
    open.blur();
    harness.flushSync();
    assert.ok(!popoverOf(container), "focus leaving the popover closes it");
  },
);

await scenario(
  "entity reference popover: the editor losing focus closes it and the blur does not reopen it",
  async () => {
    harness.setDefaultEditorHost(hostWithOpen(() => {}));
    const { container, editor, anchor } = mountReferenceEditor();
    const pm = container.querySelector(".ProseMirror");
    pm.focus();
    editor.commands.setTextSelection(editor.view.posAtDOM(anchor, 0) + 1);
    harness.flushSync();
    assert.ok(popoverOf(container), "a focused caret on the reference shows the popover");
    pm.blur();
    harness.flushSync();
    assert.ok(!popoverOf(container), "the editor blurring closes the popover");
  },
);

harness.setDefaultEditorHost(null);

for (const outcome of ["success", "lost reply", "conflict"]) {
  await scenario(`Language Overview preserves edits during atomic save (${outcome})`, async () => {
    const target = document.createElement("div");
    document.body.appendChild(target);
    let leave;
    let resume;
    let entity = { id: "language", name: "Original", revision: "r1", documents: [] };
    const updates = [];
    const context = {
      entities: {
        get: async () => entity,
        async saveEntry(input, requestId) {
          assert.ok(requestId);
          assert.equal(input.expectedRevision, entity.revision);
          updates.push(input);
          if (updates.length === 1) await new Promise((resolve) => (resume = resolve));
          if (outcome === "conflict") throw new Error("field revision conflict");
          entity = { ...entity, name: input.name, revision: input.name };
          if (outcome === "lost reply" && updates.length === 1) throw new Error("reply lost");
          return { entity_revision: entity.revision, field_revisions: [], document_revision: "" };
        },
      },
      fields: { listRecords: async () => [] },
    };
    const workspace = harness.mount(harness.LanguageOverview, {
      target,
      props: {
        context,
        active: true,
        selectedLanguage: entity,
        registerLeaveGuard: (guard) => (leave = guard),
        onLanguageChanged() {},
        onLanguageArchived() {},
      },
    });
    try {
      harness.flushSync();
      await wait(0);
      harness.flushSync();
      const name = target.querySelector('[name="overviewName"]');
      const type = (control, value) => {
        control.value = value;
        control.dispatchEvent(new window.Event("input", { bubbles: true }));
        harness.flushSync();
      };
      type(name, "First");
      if (outcome === "conflict") type(target.querySelector('[name="overview-nativeName"]'), "Local");
      target.querySelector(".language-toolbar-actions button").click();
      await wait(0);
      assert.equal(typeof resume, "function");
      type(name, "Newest");
      assert.equal(await leave(), false, "the form must remain mounted while verifying a save");
      resume();
      await wait(0);
      harness.flushSync();
      assert.equal(name.value, "Newest");
      assert.deepEqual(
        updates.map((input) => input.name),
        ["First"],
      );
      if (outcome !== "success") assert.ok(target.querySelector('[role="alert"]'));
      if (outcome === "conflict") {
        assert.equal(entity.name, "Original");
        assert.equal(updates[0].fields[0].value, "Local");
        assert.equal(target.querySelector('[name="overview-nativeName"]').value, "Local");
      } else {
        assert.equal(await leave(), true);
        assert.deepEqual(
          updates.map((input) => input.name),
          ["First", "Newest"],
        );
      }
    } finally {
      await harness.unmount(workspace);
      target.remove();
    }
  });
}

// Each tab keeps its own mounted editor. The shell gives it a fresh token
// on activation and both tabs read the same saved manuscript.
function mountWritingTab(manuscript, aiRpc) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const messages = [];
  const transfers = [];
  let send;
  const bridge = {
    async transferText(text) {
      transfers.push(text);
      return "transfer-" + transfers.length;
    },
    onHostMessage(handler) {
      send = handler;
      return () => {};
    },
    async publish(message) {
      messages.push(message);
      return true;
    },
  };
  const rpc = {
    async call(method) {
      if (method === "entity.get") return { id: "a", name: "Alpha" };
      if (method === "document.list") {
        await aiRpc?.beforeRead?.();
        return manuscript ? [{ ...manuscript, format: "markdown" }] : [];
      }
      if (aiRpc && method.startsWith("ai.")) return aiRpc.call(method);
      throw new Error(`Unexpected Writing RPC ${method}`);
    },
  };
  const workspace = harness.mount(harness.WritingWorkspace, { target, props: { bridge, rpc } });
  harness.flushSync();
  return {
    target,
    send,
    transfers,
    messages,
    editor: () => target.querySelector(".ProseMirror").editor,
    async load(token) {
      send({
        type: "writing.load",
        entityId: "a",
        token,
        revision: manuscript?.revision ?? "",
        editable: true,
        mode: "edit",
        placeholder: "",
      });
      // Render the read-only state while the document request is in flight.
      harness.flushSync();
      await wait(0);
      harness.flushSync();
    },
    async flush() {
      send({ type: "writing.flush", requestId: "flush" });
      await wait(0);
      const reply = messages.shift();
      assert.equal(reply?.kind, "flush-reply");
      return reply.draft;
    },
    async destroy() {
      await harness.unmount(workspace);
      target.remove();
    },
  };
}

await scenario("Writing distinguishes empty articles from prose and focuses Start writing", async () => {
  const tab = mountWritingTab({ body: "", revision: "r1" });
  const press = async (name) => {
    const button = [...tab.target.querySelectorAll("button")].find((item) => item.textContent.trim() === name);
    assert.ok(button, name);
    button.click();
    await wait(0);
    harness.flushSync();
  };
  try {
    await tab.load("empty");
    await press("Article");
    await press("Start writing");
    assert.equal(document.activeElement, tab.editor().view.dom);
    tab.editor().commands.insertContent("The river froze.");
    await press("Article");
    assert.equal(tab.target.querySelector(".empty-article"), null);
    assert.match(tab.target.textContent, /The river froze/);
    await press("Edit");
    tab.editor().commands.clearContent(true);
    await press("Article");
    assert.ok(tab.target.querySelector(".empty-article"));
  } finally {
    await tab.destroy();
  }
});

await scenario("A pooled Writing tab returns to one pending request and keeps the edited review", async () => {
  const poll = Promise.withResolvers();
  const requests = [];
  const tab = mountWritingTab(
    { body: "Original.\n", revision: "r1" },
    {
      call(method) {
        requests.push(method);
        if (method === "ai.request.start") return { requestId: "test" };
        if (method === "ai.request.poll") return poll.promise;
        if (method === "ai.request.citations") return [];
        throw Error(method);
      },
    },
  );
  const button = (name) => [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === name);
  try {
    await tab.load("initial");
    tab.send({
      type: "writing.ai-state",
      enabled: true,
      providerName: "Fixture",
      templates: [
        { id: "generate", label: "Harbor", instruction: "First" },
        { id: "custom", label: "Harbor", instruction: "Second", requiresSelection: true },
      ],
    });
    harness.flushSync();
    tab.target.querySelector(".ai-toolbar-button").click();
    harness.flushSync();
    assert.ok(button("Harbor (2)").disabled);
    button("Harbor (1)").click();
    harness.flushSync();
    button("Generate text").click();
    await wait(15);
    await tab.load("pending");
    poll.resolve([{ sequence: 0, phase: "completed", output: "Draft" }]);
    await wait(25);
    const field = document.querySelector(".ai-proposal-editor");
    field.value = "My edits";
    field.dispatchEvent(new window.Event("input", { bubbles: true }));
    await tab.load("review");
    assert.equal(document.querySelector(".ai-proposal-editor").value, "My edits");
    assert.deepEqual(requests, ["ai.request.start", "ai.request.poll", "ai.request.citations"]);
  } finally {
    await tab.destroy();
  }
});

for (const [mode, body, proposal, expected] of [
  ["generate", "Before sound after.", " bell", "Before sound bell after."],
  ["generate", "A whole book.", " Next.", "A whole book. Next."],
  ["custom", "Before sound after.", "rain", "Before rain after."],
  ["generate", "No space period.", "Next.", "No space period.Next."],
  ["generate", "A period.", " Next.", "A period. Next."],
  ["rewrite", "Saw [[]](e-7) here.", "Saw [[]](e-7) here.", "Saw Selene here."],
  ["rewrite", "Saw [[]](e-7) here.", "Met [[]](e-7) here.", "Met Selene here."],
]) {
  await scenario("Writing AI " + mode + " preserves " + body + " → " + expected, async () => {
    const tab = mountWritingTab(
      { body: body + "\n", revision: "r1" },
      {
        call(method) {
          if (method === "ai.request.start") return { requestId: "test" };
          if (method === "ai.request.poll") return [{ sequence: 0, phase: "completed", output: proposal }];
          if (method === "ai.request.citations") return [];
          throw Error(method);
        },
      },
    );
    const button = (name) => [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === name);
    try {
      await tab.load("ai");
      tab.send({
        type: "writing.ai-state",
        enabled: true,
        providerName: "Fixture",
        templates: [{ id: mode, label: "Run test", instruction: "Propose", requiresSelection: mode === "rewrite" }],
      });
      const reference = (name) => tab.send({ type: "writing.reference", token: "ai", id: "e-7", name, deleted: false });
      reference("Selene");
      harness.flushSync();
      await wait(15);
      const editor = tab.editor();
      if (body.includes("sound")) editor.commands.setTextSelection({ from: 8, to: 13 });
      else if (body.includes("period")) editor.commands.focus("end");
      else editor.commands.selectAll();
      if (body.includes("period")) editor.commands.setTextSelection(body.length + 1);
      harness.flushSync();
      tab.target.querySelector(".ai-toolbar-button").click();
      harness.flushSync();
      button("Run test").click();
      harness.flushSync();
      button(mode === "generate" ? "Generate text" : "Generate rewrite").click();
      for (let i = 0; i < 50 && !button("Accept proposal"); i++) await wait(10);
      button("Accept proposal").click();
      await wait(30);
      assert.equal(editor.getText(), expected);
      if (mode !== "rewrite") assert.equal(harness.markdownFromEditorHtml(harness.editorHtml(editor)).trim(), expected);
      if (mode === "rewrite") {
        assert.equal(harness.markdownFromEditorHtml(harness.editorHtml(editor)).trim(), proposal);
        reference("Renamed");
        await wait(10);
        assert.equal(editor.getText(), expected.replace("Selene", "Renamed"));
      }
    } finally {
      await tab.destroy();
    }
  });
}

for (const outcome of [
  "rewrite",
  "generate",
  "competing revision",
  "discard during read",
  "edit during read",
  "AI disabled",
]) {
  await scenario("Writing AI acceptance with " + outcome, async () => {
    const manuscript = { body: "First tide, second tide. End.\n", revision: "r1" };
    const rpc = {
      call(method) {
        if (method === "ai.request.start") return { requestId: "test" };
        if (method === "ai.request.poll") return [{ sequence: 0, phase: "completed", output: "GLOW" }];
        if (method === "ai.request.result") return { output: "GLOW" };
        if (method === "ai.request.citations") return [];
        throw new Error(method);
      },
    };
    const tab = mountWritingTab(manuscript, rpc);
    const button = (name) => [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === name);
    const generate = outcome === "generate";
    const template = {
      id: generate ? "generate" : "rewrite",
      label: "Test AI",
      instruction: "Rewrite",
      requiresSelection: !generate,
    };
    const aiState = { type: "writing.ai-state", enabled: true, providerName: "Fixture", templates: [template] };
    try {
      await tab.load("ai");
      tab.send(aiState);
      harness.flushSync();
      const editor = tab.editor();
      const from = editor.getText().lastIndexOf(generate ? "End" : "tide") + 1;
      editor.commands.setTextSelection({ from, to: generate ? from : from + 4 });
      harness.flushSync();
      tab.target.querySelector(".ai-toolbar-button").click();
      harness.flushSync();
      button("Test AI").click();
      harness.flushSync();
      button(generate ? "Generate text" : "Generate rewrite").click();
      for (let n = 0; n < 50 && !button("Accept proposal"); n++) await wait(10);
      assert.ok(button("Accept proposal"), "a completed draft is reviewable");
      if (outcome === "competing revision") manuscript.revision = "r2";
      if (outcome === "AI disabled") {
        tab.send({ ...aiState, enabled: false });
        harness.flushSync();
        assert.ok(!button("Accept proposal"));
      } else {
        let resume;
        if (outcome.endsWith("during read")) rpc.beforeRead = () => new Promise((resolve) => (resume = resolve));
        button("Accept proposal").click();
        if (outcome === "discard during read") button("Discard").click();
        if (outcome === "edit during read") {
          const field = document.querySelector(".ai-proposal-editor");
          field.value = "Changed";
          field.dispatchEvent(new window.Event("input", { bubbles: true }));
        }
        resume?.();
      }
      await wait(30);
      if (outcome === "rewrite" || generate) {
        const expected = generate ? "First tide, second tide. GLOWEnd." : "First tide, second GLOW. End.";
        assert.equal(editor.getText(), expected);
        assert.ok(tab.messages.some((m) => m.kind === "draft" && m.draft.text === expected + "\n"));
        assert.ok(editor.commands.undo());
        assert.equal(editor.getText(), manuscript.body.trim());
      } else {
        assert.equal(editor.getText(), manuscript.body.trim());
        assert.ok(!tab.messages.some((m) => m.kind === "draft"), "no stale draft reaches the shell");
        if (outcome === "competing revision") assert.match(document.body.textContent, /document changed/);
      }
    } finally {
      await tab.destroy();
    }
  });
}

await scenario("Writing refreshes generated labels in both modes, preserving custom labels and history", async () => {
  const tab = mountWritingTab({ body: "[[]](e-7) and [[the keeper]](e-7)\n", revision: "r1" });
  try {
    await tab.load("here");
    const update = async (name, deleted = false, token = "here") => {
      tab.send({ type: "writing.reference", token, id: "e-7", name, deleted });
      harness.flushSync();
      await wait(10);
    };
    const labels = () => [...tab.target.querySelectorAll('a[data-entity-id="e-7"]')].map((a) => a.textContent);
    await update("Mira Lake", true);
    assert.deepEqual(labels(), ["Mira Lake", "the keeper"]);
    await update("Mira North Shore");
    assert.match(tab.target.textContent, /6 words/);
    await update("Mira Shore");
    await update("Old", false, "stale");
    assert.deepEqual(labels(), ["Mira Shore", "the keeper"]);
    assert.equal(tab.editor().can().undo(), false);
    [...tab.target.querySelectorAll("button")].find((item) => item.textContent.trim() === "Article").click();
    await update("Mira Vale", true);
    assert.deepEqual(labels(), ["Mira Vale", "the keeper"]);
    assert.match(tab.target.querySelector("a[data-entity-id]").title, /Archive/);
    await update("Restored");
    assert.deepEqual(labels(), ["Restored", "the keeper"]);
    assert.equal(tab.target.querySelector("a[data-entity-id]").title, "");
  } finally {
    await tab.destroy();
  }
});

await scenario("plain paste keeps verse spacing through save and reopen", async () => {
  const { pm, editor, handle } = mountEditor(harness.mountRunesParent);
  pm.focus();
  editor.view.pasteText("Alpha  Bravo   Charlie\nDelta    Echo\nFinish.");
  handle.flushEditor();
  const markdown = records.at(-1).value;
  assert.match(markdown, /Alpha  Bravo   Charlie/);
  assert.match(markdown, /Delta    Echo/);
  const reopened = mountReferenceEditor({ initialValue: markdown });
  assert.equal(reopened.editor.getText(), editor.getText());
});

await scenario("plain pasted file links stay local and a web URL remains a link", async () => {
  const { pm, editor, handle } = mountEditor(harness.mountRunesParent);
  pm.focus();
  editor.view.pasteText("Chart: [Quay](Quay.md) and [Harbor](Harbor.txt) https://example.org");
  await wait(20);
  handle.flushEditor();
  assert.doesNotMatch(records.at(-1).value, /https?:\/\/(?:Quay|Harbor)/i);
  assert.deepEqual(
    [...pm.querySelectorAll("a")].map((a) => a.getAttribute("href")),
    ["https://example.org"],
  );
});

await scenario("heading edit keeps comments and footnotes with working Article anchors", async () => {
  const body = "# City\n\n<!-- reveal the key in chapter seven -->\n\nIt sank.[^fog]\n\n[^fog]: See the old map.\n";
  const tab = mountWritingTab({ body, revision: "r1" });
  try {
    await tab.load("notes");
    tab.editor().commands.insertContentAt(1, "Old ");
    const draft = await tab.flush();
    assert.equal(draft.text, body.replace("# City", "# Old City"));
    [...tab.target.querySelectorAll("button")].find((item) => item.textContent.trim() === "Article").click();
    await wait(10);
    const article = tab.target.querySelector(".markdown-article");
    const links = [...article.querySelectorAll("a[href^='#user-content-fn']")];
    assert.equal(links.length, 2);
    for (const link of links) assert.ok(article.querySelector(link.getAttribute("href")), link.outerHTML);
  } finally {
    await tab.destroy();
  }
});

await scenario("Writing delivers continuous edits to a large manuscript through text transfer", async () => {
  const body = "A distant shore. ".repeat(9000).trimEnd();
  const tab = mountWritingTab({ body: body + "\n", revision: "r1" });
  const original = performance.now;
  try {
    await tab.load("large");
    const editor = tab.editor();
    let now = 0;
    performance.now = () => now;
    // Three consecutive editor deadlines reach the Writing deadline with no idle pause.
    for (let burst = 0; burst < 3; burst++) {
      for (let step = 0; step <= 5; step++) {
        now = burst * 500 + step * 100;
        editor.commands.insertContentAt(editor.state.doc.content.size - 1, "x");
      }
      await wait(0);
    }
    // The editor timer schedules a second task for the bridge.
    await wait(0);
    assert.equal(tab.transfers.length, 1);
    assert.ok(tab.transfers[0] === body + "x".repeat(18) + "\n", "the transfer contains all 18 edits");
    assert.deepEqual(tab.messages.shift(), {
      kind: "draft",
      draft: { entityId: "a", token: "large", transfer: "transfer-1" },
    });
    assert.equal(await tab.flush(), null);
  } finally {
    performance.now = original;
    await tab.destroy();
  }
});

await scenario("duplicated Writing tabs reload each other's saved edits in both directions", async () => {
  const manuscript = { body: "First\n", revision: "r1" };
  const original = mountWritingTab(manuscript);
  const copy = mountWritingTab(manuscript);
  try {
    await original.load("original-1");
    await copy.load("copy-1");
    for (const [writer, reader, token, nextToken, addition, revision] of [
      [copy, original, "copy-1", "original-2", " second", "r2"],
      [original, copy, "original-2", "copy-2", " third", "r3"],
    ]) {
      const expected = manuscript.body.trimEnd() + addition;
      const editor = writer.editor();
      editor.commands.insertContentAt(editor.state.doc.content.size - 1, addition);
      const draft = await writer.flush();
      assert.deepEqual(draft, { entityId: "a", token, text: expected + "\n" });
      manuscript.body = draft.text;
      manuscript.revision = revision;
      writer.send({ type: "writing.saved", entityId: "a", revision });

      await reader.load(nextToken);
      assert.equal(reader.target.querySelector(".writing-save-error")?.textContent, undefined);
      assert.equal(reader.editor().getText(), expected);
      assert.equal(await reader.flush(), null, "reloading a revision must not create a draft");
    }
  } finally {
    await original.destroy();
    await copy.destroy();
  }
});

await scenario("Writing preserves a genuine unsent edit when a newer revision arrives", async () => {
  const manuscript = { body: "First\n", revision: "r1" };
  const tab = mountWritingTab(manuscript);
  try {
    await tab.load("original");
    const editor = tab.editor();
    editor.commands.insertContentAt(editor.state.doc.content.size - 1, " local");
    manuscript.body = "Changed in copy\n";
    manuscript.revision = "r2";
    await tab.load("replacement");
    assert.match(tab.target.querySelector(".writing-save-error").textContent, /unsaved changes/);
    assert.equal(tab.editor().getText(), "First local");
    assert.deepEqual(await tab.flush(), { entityId: "a", token: "original", text: "First local\n" });
  } finally {
    await tab.destroy();
  }
});

await scenario("Writing toggles shell Details without replacing the draft or accepting stale pane state", async () => {
  const tab = mountWritingTab({ body: "First\n", revision: "r1" });
  try {
    await tab.load("current");
    const editor = tab.editor();
    editor.commands.insertContentAt(editor.state.doc.content.size - 1, " local");
    const button = tab.target.querySelector(".details-toggle");
    assert.equal(button.textContent.trim(), "Details");
    assert.equal(button.getAttribute("aria-pressed"), "false");
    button.click();
    assert.deepEqual(tab.messages.at(-1), {
      kind: "request-details",
      source: "button",
      token: "current",
      entityId: "a",
    });
    tab.send({ type: "writing.details", token: "current", open: true });
    tab.send({ type: "writing.details", token: "previous", open: false });
    harness.flushSync();
    assert.equal(button.getAttribute("aria-pressed"), "true");
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    button.dispatchEvent(escape);
    await wait(40);
    assert.deepEqual(tab.messages.at(-1), {
      kind: "request-details",
      source: "escape",
      token: "current",
      entityId: "a",
    });
    button.blur();
    tab.send({ type: "writing.details", token: "current", open: false });
    tab.send({ type: "writing.focus", target: "details" });
    harness.flushSync();
    assert.ok(document.activeElement === button, "Escape in the shell returns focus to Details");
    assert.equal(button.getAttribute("aria-pressed"), "false");
    assert.ok(tab.editor() === editor);
    assert.equal(editor.getText(), "First local");
    assert.ok(editor.commands.undo());
    assert.equal(editor.getText(), "First");
  } finally {
    await tab.destroy();
  }
});

await scenario("Writing focuses an untouched manuscript after a group shortcut", async () => {
  const tab = mountWritingTab();
  try {
    document.activeElement?.blur();
    const loading = tab.load("t");
    tab.send({ type: "writing.focus" });
    await loading;
    const editor = tab.target.querySelector(".ProseMirror");
    assert.ok(editor);
    assert.ok(document.activeElement === editor, "first focus must reach the editable surface");
    const control = tab.target.querySelector("button");
    control.focus();
    tab.send({ type: "writing.focus" });
    harness.flushSync();
    assert.ok(document.activeElement === control, "a focused control keeps keyboard focus");
  } finally {
    await tab.destroy();
  }
});

console.log(
  `insideReactiveUpdate(): removal blur -> ${contexts.removal}, plain event handler blur -> ${contexts.plainEvent}`,
);

await rm(outDir, { recursive: true, force: true });
if (failures.length) {
  console.error(`${failures.length} scenario(s) failed`);
  process.exit(1);
}
