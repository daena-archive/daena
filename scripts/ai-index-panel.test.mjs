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
          ? 'export { mount, unmount, tick } from "svelte"; export { default as Settings } from "../src/lib/SettingsView.svelte"; export { default as Panel } from "../src/lib/ai/ProjectAiSettingsPanel.svelte";'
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
const { mount, unmount, tick, Panel, Settings } = await import(pathToFileURL(resolve(outDir, "panel.mjs")).href);

for (const state of ["indexing", "failed", "partially_stale"]) {
  const target = document.createElement("div");
  document.body.appendChild(target);
  const changes = [];
  let cancelled = false;
  let retried = false;
  let refreshes = 0;
  const consentChanges = [];
  const panel = mount(Panel, {
    target,
    props: {
      enabled: true,
      provider: {
        id: "provider",
        model: "chat",
        endpoint: "https://example.org/v1",
        embeddingModel: "embed",
        capabilities: ["text.embed"],
      },
      imageProvider: { enabled: false, endpoint: "", model: "" },
      aiModels: [],
      aiModelsMessage: "",
      aiModelsBusy: false,
      aiStatus: null,
      templates: [],
      aiSettings: { connections: [], savedBindings: {}, projectBindings: {} },
      actions: {},
      remoteConsent: state !== "partially_stale",
      aiIndexBusy: false,
      aiIndexMessage: "",
      aiIndexStatus: {
        state,
        message: state === "indexing" ? "Updating 2 sources · batch 3 of 5" : "Harbour (document)",
      },
      onProviderChange: (...args) => changes.push(args),
      onRemoteConsent: (allowed) => consentChanges.push(allowed),
      onAiIndexCancel: () => {
        cancelled = true;
      },
      onAiIndexRebuild: () => {
        retried = true;
      },
      onAiIndexRefresh: () => {
        refreshes++;
      },
    },
  });
  await tick();
  const button = (text) => [...target.querySelectorAll("button")].find((el) => el.textContent.trim() === text);
  const toggle = [...target.querySelectorAll("label")]
    .find((el) => el.textContent.includes("Update automatically"))
    .querySelector("input");
  assert.equal(toggle.disabled, state === "partially_stale");
  const allowed = state !== "partially_stale";
  assert.equal(button(allowed ? "Allow remote provider" : "Revoke"), undefined);
  button(allowed ? "Revoke" : "Allow remote provider").click();
  assert.deepEqual(consentChanges, [!allowed]);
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
    assert.equal(button("Build semantic index").disabled, !allowed);
  }
  await unmount(panel);
  target.remove();
}
console.log("Rendered AI index controls passed");

// Application settings require no open project. All key input stays in the host.
const openai = { id: "openai", adapter: "openai-compatible", name: "OpenAI", endpoint: "https://api.openai.com/v1" };
const router = { ...openai, id: "openrouter", name: "OpenRouter", endpoint: "https://openrouter.ai/api/v1" };
const local = { ...openai, id: "ollama", name: "Ollama", endpoint: "http://127.0.0.1:11434/v1" };
const aiSettings = {
  connections: [openai, router, local],
  projectBindings: { "/Book": openai, "/Notes": local },
  savedBindings: { "/Notes": [openai] },
};
const calls = [];
let unavailable = true;
let cancelled = true;
window.__TAURI_INTERNALS__ = {
  async invoke(command, args) {
    calls.push({ command, args });
    if (command === "ai_test_connection") return { models: ["chat"], status: { error: null } };
    assert.equal(command, "ai_connection_key");
    assert.deepEqual(Object.keys(args).sort(), ["action", "connection"]);
    if (args.connection.id === "openrouter" && unavailable) throw new Error("Locked");
    if (args.action === "add" && cancelled) return null;
    return args.action === "status" ? args.connection.id === "openai" : args.action !== "remove";
  },
};
let selected;
let saved;
const actions = {
  saveConnection: async (value) => {
    saved = value;
  },
  selectConnection: async (value) => {
    selected = value;
  },
  keyChanged() {},
};
const target = document.createElement("div");
document.body.appendChild(target);
const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 0));
  await tick();
};
const click = async (parent, label) => {
  const button = [...parent.querySelectorAll("button")].find((el) => el.textContent.trim() === label);
  assert.ok(button && !button.disabled, label);
  button.click();
  await settle();
};
const settings = mount(Settings, {
  target,
  props: {
    aiSettings,
    actions,
    recentProjects: [],
    version: "test",
  },
});
await click(target, "AI providers");
assert.equal(calls.length, 2);
assert.equal(target.querySelector('input[type="password"]'), null);
const [first, second, third] = target.querySelectorAll("article");
assert.match(first.textContent, /Key saved/);
assert.match(second.textContent, /Store unavailable/);
assert.doesNotMatch(third.textContent, /Add key|Replace key/);
unavailable = false;
await click(second, "Refresh key status");
await click(second, "Add key");
assert.match(second.textContent, /No key/);
cancelled = false;
await click(second, "Add key");
assert.match(second.textContent, /Key saved/);
await click(first, "Replace key");
assert.match(first.textContent, /\/Book/);
assert.match(first.textContent, /\/Notes/);
await click(first, "Cancel");
await click(first, "Remove key");
await click(first, "Confirm remove");
assert.equal(calls.at(-1).args.connection.id, "openai");
assert.match(first.textContent, /No key/);
assert.match(second.textContent, /Key saved/);
await click(second, "Test connection");
assert.match(second.textContent, /Generation was not tested/);
await click(target, "Add provider");
await click(target, "Save provider");
assert.deepEqual(saved, openai);
const preset = target.querySelector("form select");
const address = target.querySelector('form input[type="url"]');
const choose = async (id) => {
  preset.value = id;
  preset.dispatchEvent(new window.Event("change", { bubbles: true }));
  await settle();
};
await choose("anthropic");
assert.equal(address.readOnly, true);
assert.equal(address.value, "https://api.anthropic.com/v1");
await click(target, "Save provider");
assert.deepEqual(saved, {
  id: "anthropic",
  name: "Anthropic",
  adapter: "anthropic-compatible",
  endpoint: address.value,
});
await choose("anthropic-compatible");
assert.equal(address.readOnly, false);
assert.equal(address.value, "");
address.value = "https://gateway.example.org/proxy/v1";
address.dispatchEvent(new window.Event("input", { bubbles: true }));
await settle();
await click(target, "Save provider");
const gateway = {
  id: "anthropic-compatible",
  name: "Anthropic-compatible",
  adapter: "anthropic-compatible",
  endpoint: address.value,
};
assert.deepEqual(saved, gateway);
await choose("openai");
await click(target, "Save provider");
assert.deepEqual(saved, openai);
await unmount(settings);

{
  const templates = [
    { id: "harbor", label: "Harbor voice", instruction: "Copper moon", kind: "editor", enabled: true },
    { id: "ferry", label: "Ferry voice", instruction: "Golden ferry", kind: "editor", enabled: true },
  ];
  const savedTemplates = [];
  const settings = mount(Panel, {
    target,
    props: {
      provider: { ...local, model: "chat", capabilities: [] },
      enabled: true,
      aiSettings,
      actions,
      aiModels: [],
      templates,
      imageProvider: { enabled: false, endpoint: "", model: "" },
      onTemplatesChange: (next) => savedTemplates.push(next),
    },
  });
  await settle();
  const button = (text) => [...target.querySelectorAll("button")].find((el) => el.textContent.trim() === text);
  assert.equal(button("Build semantic index").disabled, true);
  assert.match(target.textContent, /Enable Embeddings/);
  const input = async (selector, value) => {
    const element = target.querySelector(selector);
    element.value = value;
    for (const event of ["input", "change"]) element.dispatchEvent(new window.Event(event, { bubbles: true }));
    await settle();
  };
  await input(".template-editor input", "  ");
  assert.match(target.textContent, /Enter a name/);
  assert.equal(target.querySelector(".template-editor input").value, "Harbor voice");
  await input(".template-editor input", " ferry VOICE ");
  assert.match(target.textContent, /already in use/);
  await input(".add-custom input", "Harbor voice");
  await input(".add-custom textarea", "Another instruction");
  assert.equal(button("Add template").disabled, true);
  assert.equal(savedTemplates.length, 0);
  await input(".template-editor input", " Pier voice ");
  assert.deepEqual(savedTemplates, [[{ ...templates[0], label: "Pier voice" }, templates[1]]]);
  await unmount(settings);
}

const panel = mount(Panel, {
  target,
  props: {
    projectName: "Harbour",
    provider: { ...openai, model: "chat", capabilities: [] },
    enabled: false,
    onToggleAi: () => assert.fail("expanding a section enabled AI"),
    onRemoteConsent: () => assert.fail("expanding a section granted access"),
    aiSettings,
    actions,
    aiModels: [],
    templates: [],
    imageProvider: { enabled: false, endpoint: "", model: "" },
  },
});
await settle();
assert.equal(target.querySelector(".ai-state h2").textContent, "AI is off for Harbour");
const setup = [...target.querySelectorAll(".ai-panel > details")];
assert.equal(setup.length, 3);
assert.equal(setup[0].textContent.match(/Project provider/g)?.length, 1);
assert.equal(setup[1].textContent.match(/ComfyUI/g)?.length, 1);
assert.match(setup[1].textContent, /all projects on this computer/);
assert.match(setup[0].textContent, /Switching stops/);
for (const row of setup) {
  assert.equal(row.open, false);
  row.querySelector("summary").click();
  await settle();
}
assert.equal(target.querySelector(".ai-state h2").textContent, "AI is off for Harbour");
await click(target.querySelectorAll("article")[1], "Use in project");
assert.deepEqual(selected, router);
assert.match(target.textContent, /Embedding model/);
await unmount(panel);
for (const supported of [true, false]) {
  const changes = [];
  const messages = mount(Panel, {
    target,
    props: {
      provider: { ...gateway, model: "writer", capabilities: ["text.embed"], automaticIndex: true },
      enabled: true,
      aiSettings: { ...aiSettings, connections: [gateway] },
      actions,
      aiModels: [],
      aiStructuredModels: supported ? ["writer"] : [],
      templates: [],
      aiStatus: { error: "AuthenticationFailed" },
      imageProvider: { enabled: false, endpoint: "", model: "" },
      onProviderChange: (...args) => changes.push(args),
    },
  });
  await settle();
  assert.doesNotMatch(target.textContent, /Switching stops/);
  assert.match(target.textContent, /Keyword retrieval/);
  assert.match(target.textContent, /Authentication failed/);
  assert.doesNotMatch(
    target.textContent,
    /Embedding model|Build semantic index|Update automatically|passages for embedding/,
  );
  const schema = [...target.querySelectorAll("label")].find((el) => el.textContent.includes("Structured output"));
  assert.equal(schema.querySelector("input").disabled, !supported);
  const model = target.querySelector('input[list="ai-model-options"]');
  model.value = "manual-model";
  model.dispatchEvent(new window.Event("input", { bubbles: true }));
  assert.deepEqual(changes, [["model", "manual-model"]]);
  await unmount(messages);
}
target.remove();
console.log("Rendered saved provider, native key actions and project picker passed");
