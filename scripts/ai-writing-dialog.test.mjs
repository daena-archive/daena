import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";

// Bundle the actual webview dialog with the client runtime and drive it through
// its broker interface, including the buttons rendered after terminal events.
const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/ai-writing-dialog");
const entry = resolve(root, "scripts/ai-writing-dialog-entry.svelte.js");
await build({
  root,
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    {
      name: "dialog-entry",
      resolveId: (id) => (id === entry ? entry : null),
      load: (id) =>
        id === entry
          ? 'export { setDisplayLanguage } from "../src/lib/i18n/index.ts"; export const tab = $state({token:"initial"}); export { mount, unmount, tick } from "svelte"; export { default as Dialog } from "../packages/modules/writing/src/AiRewriteDialog.svelte";'
          : null,
    },
  ],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: { entry, formats: ["es"], fileName: () => "dialog.mjs" },
  },
});

const window = new Window({ url: "http://localhost/" });
Object.assign(globalThis, { window, document: window.document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, tick, Dialog, tab, setDisplayLanguage } = await import(
  pathToFileURL(resolve(outDir, "dialog.mjs")).href
);

for (const phase of ["cancelled", "failed", "deadline_exceeded", "completed"]) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const text = phase === "completed" ? "Complete draft" : "Partial";
  let accepted;
  let revision = "r1";
  let releases = 0;
  let closed = false;
  let retry = false;
  const cancelled = Promise.withResolvers();
  const source = {
    sourceKind: "document",
    entityId: "chapter",
    documentId: "doc",
    revision: "r1",
    canonicalPath: "entities/chapter/document.md",
    byteStart: 3,
    byteEnd: 14,
  };
  const field = {
    sourceKind: "field",
    entityId: "chapter",
    canonicalPath: "entities/chapter/fields/writing-notes.json",
    revision: "notes-1",
  };
  const evidence = {
    sources: [],
    excerpts: ["Quoted text", "writing notes first draft"],
    omitted: 3,
    omittedSources: 1,
    hybrid: false,
    lexicalFallback: true,
  };
  const dialog = mount(Dialog, {
    target,
    props: {
      get refreshToken() {
        return tab.token;
      },
      providerName: "Test",
      mode: "rewrite",
      instruction: "Rewrite",
      selectionMarkdown: "Before",
      selectionPlain: "Before",
      generationContext: "",
      entityId: "entry",
      entityName: "Entry",
      prepare: async () => "Before",
      accept: async (proposal) => {
        accepted = proposal;
        return null;
      },
      onClose() {
        closed = true;
      },
      rpc: {
        async call(method) {
          if (method === "ai.request.start") return { requestId: "test" };
          if (method === "ai.request.poll") {
            if (retry) return cancelled.promise;
            return [
              { sequence: 0, phase: "delta", delta: "Partial" },
              { sequence: 1, phase, output: text, evidence, error: "RemoteContextDenied" },
            ];
          }
          if (method === "ai.request.cancel") {
            cancelled.resolve([{ sequence: 0, phase: "cancelled" }]);
            return;
          }
          if (method === "entity.get") return { name: "Chapter 2" };
          if (method === "field.list")
            return [{ namespace: "writing", key: "notes", value: "first draft", revision: "notes-1" }];
          if (method === "document.list")
            return [{ id: "doc", revision, body: revision === "r1" ? "é\nQuoted text\nAfter" : "Edited passage" }];
          assert.equal(method, "ai.request.citations");
          releases++;
          return [source, field];
        },
      },
    },
  });
  const button = (label) => [...target.querySelectorAll("button")].find((el) => el.textContent.trim() === label);
  assert.match(target.textContent, /World relationship/);
  button("Generate rewrite").click();
  await new Promise((done) => setImmediate(done));
  await tick();
  const accept = button("Accept proposal");
  if (phase === "completed" || phase === "deadline_exceeded") {
    assert.ok(accept, phase);
    assert.equal(releases, 1);
    assert.match(target.textContent, /Keyword search only/);
    assert.match(target.textContent, /3 passages omitted/);
    assert.match(target.textContent, /source was left out entirely/);
    assert.match(target.textContent, /Quoted text/);
    assert.match(target.textContent, /Chapter 2/);
    assert.match(target.textContent, /Current/);
    target.querySelector("summary").click();
    button("View source").click();
    await tick();
    assert.equal(target.querySelector("mark").textContent, "Quoted text");
    assert.match(target.textContent, /Line 2/);
    assert.match(target.textContent, /After/);
    button("Next").click();
    await tick();
    assert.match(target.textContent, /first draft/);
    assert.equal(target.querySelector("mark"), null);
    button("Previous").click();
    await tick();
    assert.equal(target.querySelector("mark").textContent, "Quoted text");
    await window.happyDOM.waitUntilComplete();
    await tick();
    revision = "r2";
    tab.token = phase; // The workspace sends a new token when the pooled tab returns.
    await new Promise((done) => setImmediate(done));
    await tick();
    assert.match(target.textContent, /Changed/);
    assert.match(target.textContent, /Quoted text/);
    assert.equal(target.querySelector("mark"), null);
    assert.match(target.textContent, /Edited passage/);
    button("Back to excerpts").click();
    await tick();
    if (phase === "deadline_exceeded") assert.match(target.textContent, /partial proposal/);
    const editor = target.querySelector(".ai-proposal-editor");
    editor.value = "";
    editor.dispatchEvent(new window.Event("input", { bubbles: true }));
    await tick();
    assert.ok(target.querySelector(".ai-proposal-editor") === editor, "clearing text keeps the editor mounted");
    assert.ok(target.querySelector("summary"), "editing retains evidence");
    assert.ok(accept.disabled);
    for (const list of ["- one\n- two", "Intro\n\n- one\n- two\n\nEnd"]) {
      editor.value = list;
      editor.dispatchEvent(new window.Event("input", { bubbles: true }));
      await tick();
      assert.match(target.textContent, /block-level Markdown/);
      assert.ok(accept.disabled);
      assert.equal(editor.value, list);
    }
    const invalidDraft = editor.value;
    setDisplayLanguage("ja");
    await tick();
    assert.ok(accept.disabled);
    if (process.env.DAENA_CHECK_TRANSLATIONS) {
      assert.equal(button("提案を採用"), accept);
      assert.match(target.textContent, /ブロックレベルのMarkdown/);
    }
    assert.equal(target.querySelector(".ai-proposal-editor").value, invalidDraft);
    setDisplayLanguage("en");
    await tick();
    assert.equal(button("Accept proposal"), accept);
    editor.value = "Edited draft";
    editor.dispatchEvent(new window.Event("input", { bubbles: true }));
    await tick();
    window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape" }));
    await tick();
    assert.equal(closed, false);
    assert.match(target.textContent, /Choose Discard/);
    retry = true;
    button("Retry").click();
    await new Promise((done) => setImmediate(done));
    await tick();
    button("Cancel").click();
    await new Promise((done) => setImmediate(done));
    await tick();
    assert.equal(target.querySelector(".ai-proposal-editor").value, "Edited draft");
    assert.ok(target.querySelector("summary"));
    button("Accept proposal").click();
    assert.equal(accepted, "Edited draft");
    await tick();
    const restored = target.querySelector(".ai-proposal-editor");
    restored.value = text;
    restored.dispatchEvent(new window.Event("input", { bubbles: true }));
    await tick();
    window.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape" }));
    assert.ok(closed, "Escape still closes an untouched proposal");
  } else {
    if (phase === "failed") assert.match(target.textContent, /Project → AI → Allow remote provider/);
    assert.equal(accept, undefined, phase);
    assert.equal(target.querySelector("summary"), null);
    assert.ok(button("Generate rewrite"), phase);
  }
  await unmount(dialog);
  target.remove();
}
// Leaving the webview during draft handoff must not launch an orphan request.
{
  const target = document.createElement("div");
  document.body.appendChild(target);
  const prepared = Promise.withResolvers();
  const calls = [];
  const dialog = mount(Dialog, {
    target,
    props: {
      mode: "rewrite",
      instruction: "Rewrite",
      selectionMarkdown: "Before",
      selectionPlain: "Before",
      generationContext: "",
      entityId: "entry",
      entityName: "Entry",
      providerName: "Test",
      prepare: () => prepared.promise,
      accept: async () => null,
      onClose() {},
      rpc: {
        async call(method) {
          calls.push(method);
          throw new Error("unexpected call");
        },
      },
    },
  });
  target.querySelector(".primary-button").click();
  await tick();
  await unmount(dialog);
  prepared.resolve("Before");
  await new Promise((done) => setImmediate(done));
  assert.deepEqual(calls, []);
  target.remove();
}
await window.happyDOM.close();
console.log("Writing AI dialog terminal states passed");
