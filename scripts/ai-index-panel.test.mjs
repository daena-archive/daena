import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";

// Exercise the real desktop settings panel with a controlled host status.
const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/ai-index-panel");
const entry = resolve(root, "scripts/ai-index-panel-entry.js");
await build({
  root,
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    {
      name: "index-panel-entry",
      resolveId: (id) => (id === entry ? entry : null),
      load: (id) =>
        id === entry
          ? 'export { mount, unmount, tick } from "svelte"; export { default as Panel } from "../src/lib/ai/ProjectAiSettingsPanel.svelte";'
          : null,
    },
  ],
  build: {
    outDir,
    lib: { entry, formats: ["es"], fileName: () => "panel.mjs" },
  },
});

const window = new Window({ url: "http://localhost/" });
Object.assign(globalThis, { window, document: window.document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, tick, Panel } = await import(pathToFileURL(resolve(outDir, "panel.mjs")).href);

for (const state of ["indexing", "failed", "partially_stale"]) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const changes = [];
  let cancelled = false;
  let retried = false;
  let refreshes = 0;
  const panel = mount(Panel, {
    target,
    props: {
      enabled: true,
      provider: { id: "provider", model: "chat", endpoint: "https://example.org/v1", embeddingModel: "embed", capabilities: ["text.embed"] },
      imageProvider: { enabled: false, endpoint: "", model: "" },
      aiModels: [], aiModelsMessage: "", aiModelsBusy: false, aiStatus: null, templates: [],
      remoteCredential: null, remoteConsent: state !== "partially_stale",
      aiIndexBusy: false, aiIndexMessage: "",
      aiIndexStatus: { state, message: state === "indexing" ? "Updating 2 sources · batch 3 of 5" : "Harbour (document)" },
      onProviderChange: (...args) => changes.push(args),
      onAiIndexCancel: () => { cancelled = true; },
      onAiIndexRebuild: () => { retried = true; },
      onAiIndexRefresh: () => { refreshes++; },
    },
  });
  await tick();
  const button = (text) => [...target.querySelectorAll("button")].find((el) => el.textContent.trim() === text);
  const toggle = [...target.querySelectorAll("label")].find((el) => el.textContent.includes("Update automatically")).querySelector("input");
  assert.equal(toggle.disabled, state === "partially_stale");
  assert.match(target.textContent, /may incur charges/);
  if (state === "indexing") {
    assert.match(target.textContent, /batch 3 of 5/);
    assert.equal(button("Building index…").disabled, true);
    button("Cancel").click();
    assert.ok(cancelled);
    await new Promise((resolve) => setTimeout(resolve, 720));
    assert.ok(refreshes > 0);
  } else if (state === "failed") {
    button("Retry indexing").click();
    assert.ok(retried);
    toggle.click();
    assert.deepEqual(changes, [["automaticIndex", true]]);
  } else {
    assert.match(target.textContent, /Harbour \(document\)/);
    assert.equal(button("Build semantic index").disabled, false);
  }
  await unmount(panel);
  target.remove();
}
console.log("Rendered AI index controls passed");
