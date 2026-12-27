import assert from "node:assert/strict";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte, vitePreprocess } from "@sveltejs/vite-plugin-svelte";
import {
  DOWNLOAD_PAGE,
  cacheUpdateChannelPreference,
  formatUpdateMessage,
  normalizeUpdateChannelPreference,
  readUpdateChannelPreference,
} from "../src/lib/appUpdate.ts";

assert.equal(normalizeUpdateChannelPreference("alpha"), "alpha");
assert.equal(normalizeUpdateChannelPreference("stable"), "stable");
assert.equal(normalizeUpdateChannelPreference("nope"), "auto");

const storage = new Map();
assert.equal(readUpdateChannelPreference({ getItem: () => null }), "auto");
assert.equal(
  readUpdateChannelPreference({
    getItem() {
      throw new Error("unavailable");
    },
  }),
  "auto",
);
cacheUpdateChannelPreference("beta", { setItem: (key, value) => storage.set(key, value) });
assert.equal(
  readUpdateChannelPreference({
    getItem: (key) => storage.get(key) ?? null,
  }),
  "beta",
);

const available = {
  current: "0.1.0-alpha.6",
  latest: "v0.1.0-beta.2",
  newer: true,
  htmlUrl: `${DOWNLOAD_PAGE}/tag/v0.1.0-beta.2`,
  releaseChannel: "alpha",
  latestPrerelease: true,
  updateChannelPreference: "auto",
};
assert.equal(formatUpdateMessage({ ...available, latest: "v0.2.0" }), "Update available: v0.2.0 (preview)");
assert.equal(formatUpdateMessage(available), "Update available: v0.1.0-beta.2");
assert.equal(
  formatUpdateMessage({ ...available, newer: false, latest: "v0.1.0-alpha.6" }),
  "You're up to date (0.1.0-alpha.6, alpha channel)",
);

// Render the real Settings view with a reactive channel prop and a controlled Tauri bridge.
const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/app-update");
const entry = resolve(root, "scripts/update-entry.svelte.js");
await build({
  root,
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [
    svelte({ configFile: false, preprocess: vitePreprocess() }),
    {
      name: "update-entry",
      resolveId: (id) => (id === entry ? id : null),
      load: (id) =>
        id === entry
          ? `
        export { mount, unmount, tick } from "svelte";
        export { default as Settings } from "../src/lib/SettingsView.svelte";
        export const props = $state({ updateChannelPreference: "auto" });
      `
          : null,
    },
  ],
  build: { outDir, lib: { entry, formats: ["es"], fileName: () => "settings.mjs" } },
});
const window = new Window({ url: "http://localhost/" });
Object.assign(globalThis, { window, document: window.document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, tick, Settings, props } = await import(pathToFileURL(resolve(outDir, "settings.mjs")).href);
const checks = [];
const opened = [];
let failOpen = true;
window.__TAURI_INTERNALS__ = {
  invoke(command, args) {
    if (command === "open_external_url") {
      if (failOpen) throw new Error("Browser unavailable");
      return opened.push(args.url);
    }
    assert.equal(command, "app_check_update");
    return new Promise((resolve, reject) => checks.push({ channel: args.channelPreference, resolve, reject }));
  },
};
const target = document.body;
const settings = mount(Settings, {
  target,
  props: Object.assign(props, {
    version: available.current,
    recentProjects: [],
    themePreference: "light",
    onThemeChange: (mode) => { props.themePreference = mode; },
    themePacks: [{ pluginId: "skins", themeId: "winter", name: "Winter", pluginName: "Skins" }],
    onThemePackChange: (pack) => { props.themePack = pack; },
    onUpdateChannelChange: (channel) => {
      props.updateChannelPreference = channel;
    },
  }),
});
const settle = async () => {
  await new Promise((resolve) => setTimeout(resolve, 0));
  await tick();
};
const button = (label) => [...target.querySelectorAll("button")].find((el) => el.textContent.trim().startsWith(label));
const click = async (label) => {
  assert.equal(button(label)?.disabled, false, label);
  button(label).click();
  await settle();
};
await click("System");
assert.equal(button("System").getAttribute("aria-pressed"), "true");
const pack = target.querySelector(".settings-panel section label:last-of-type select");
pack.value = "0";
pack.dispatchEvent(new window.Event("change", { bubbles: true }));
await settle();
assert.equal(props.themePack.themeId, "winter");
assert.equal(props.themePreference, "system");
pack.value = "-1";
pack.dispatchEvent(new window.Event("change", { bubbles: true }));
await settle();
assert.equal(props.themePack, null);
const status = () => target.querySelector(".update-status").textContent.trim();
await click("Check for update");
assert.equal(button("Checking…").disabled, true);
await click("Stable");
await click("Auto");
await click("Check for update");
checks[0].reject("Expired check");
await settle();
assert.equal(status(), "");
assert.equal(button("Checking…").disabled, true);
checks[1].resolve(available);
await settle();
assert.equal(status(), "Update available: v0.1.0-beta.2");
await click("View release");
assert.equal(status(), "Browser unavailable");
failOpen = false;
await click("View release");
assert.equal(status(), "Update available: v0.1.0-beta.2");
await click("Stable");
assert.equal(status(), "");
await click("Open download page");
assert.deepEqual(opened, [available.htmlUrl, DOWNLOAD_PAGE]);
await click("Check for update");
checks[2].reject("No stable releases published yet.");
await settle();
assert.equal(status(), "No stable releases published yet.");
assert.equal(button("Check for update").disabled, false);
assert.deepEqual(
  checks.map((check) => check.channel),
  ["auto", "auto", "stable"],
);
await unmount(settings);
console.log("App update checks passed");
