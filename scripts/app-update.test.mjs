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

// Render Settings and the sidebar with the same update state and a controlled Tauri bridge.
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
        export { default as Sidebar } from "../src/lib/shell/AppSidebar.svelte";
        export { AppUpdates } from "../src/lib/app-updates.svelte.ts";
        export { setDisplayLanguage } from "../src/lib/i18n/index.ts";
        export const props = $state({});
      `
          : null,
    },
  ],
  build: { outDir, lib: { entry, formats: ["es"], fileName: () => "settings.mjs" } },
});
const window = new Window({ url: "http://localhost/" });
Object.assign(globalThis, { window, document: window.document });
Object.defineProperty(globalThis, "localStorage", { value: window.localStorage, configurable: true });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, tick, Settings, Sidebar, AppUpdates, setDisplayLanguage, props } = await import(
  pathToFileURL(resolve(outDir, "settings.mjs")).href
);
const day = 86_400_000;
let now = Date.UTC(2026, 0, 1);
const realNow = Date.now;
Date.now = () => now;
const updates = new AppUpdates();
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
    assert.deepEqual(Object.keys(args), ["channelPreference"]);
    return new Promise((resolve, reject) => checks.push({ channel: args.channelPreference, resolve, reject }));
  },
};
const target = document.body;
const settings = mount(Settings, {
  target,
  props: Object.assign(props, {
    appUpdates: updates,
    version: available.current,
    recentProjects: [],
    themePreference: "light",
    onThemeChange: (mode) => {
      props.themePreference = mode;
    },
    themePacks: [{ pluginId: "skins", themeId: "winter", name: "Winter", pluginName: "Skins" }],
    onThemePackChange: (pack) => {
      props.themePack = pack;
    },
    onUpdateChannelChange: (channel) => {
      updates.setChannel(channel);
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
const checkbox = target.querySelector(".automatic input");
assert.equal(checkbox.checked, false);
assert.match(target.textContent, /No successful check yet/);
const stop = updates.watch();
window.dispatchEvent(new window.Event("focus"));
assert.equal(checks.length, 0, "Auto channel does not opt into network requests");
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
assert.equal(updates.lastSuccess, now);
assert.match(target.textContent, /Last successful check/);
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
await click("Auto");
checkbox.click();
await settle();
assert.equal(updates.enabled, true);
assert.equal(new AppUpdates().enabled, true);
now += day - 1;
await new AppUpdates().check(true);
assert.equal(checks.length, 3, "a manual attempt counts across restarts");
now += 1;
window.dispatchEvent(new window.Event("focus"));
document.dispatchEvent(new window.Event("visibilitychange"));
void updates.check();
assert.equal(checks.length, 4, "overlapping wake and manual requests coalesce");
checks.at(-1).resolve(available);
await settle();
assert.equal(updates.notice, available.latest);
let reviews = 0;
const sidebar = mount(Sidebar, {
  target,
  props: {
    ready: false,
    recentProjects: [],
    get updateNotice() {
      return updates.notice;
    },
    onOpenUpdates: () => reviews++,
    onDismissUpdate: () => updates.dismiss(),
  },
});
await settle();
const notice = () => target.querySelector(".rail-update button");
assert.match(notice().textContent, /Update available/);
notice().click();
assert.equal(reviews, 1);
assert.deepEqual(opened, [available.htmlUrl, DOWNLOAD_PAGE], "reviewing a notice never opens the browser");
target.querySelector(".dismiss-update").click();
await settle();
assert.equal(notice(), null);
assert.equal(document.activeElement.title, "Settings");
assert.match(status(), /Update available/);
now += 3 * day;
const restarted = new AppUpdates();
const stopRestarted = restarted.watch();
window.dispatchEvent(new window.Event("pageshow"));
assert.equal(checks.length, 5, "only one overdue request after sleep");
checks.at(-1).resolve(available);
await settle();
assert.equal(restarted.notice, "", "dismissal survives restart");
assert.equal(restarted.result.latest, available.latest);
stopRestarted();
now += day;
window.dispatchEvent(new window.Event("focus"));
checks.at(-1).resolve({ ...available, latest: "v0.1.0-beta.3" });
await settle();
assert.match(notice().textContent, /beta.3/);
setDisplayLanguage("ja");
await settle();
assert.match(notice().textContent, /更新があります/);
assert.match(target.textContent, /アップデートを自動的に確認/);
setDisplayLanguage("en");
await settle();
const success = updates.lastSuccess;
now += day;
void updates.check(true);
checks.at(-1).reject("Offline");
await settle();
assert.equal(status(), "Offline");
assert.equal(notice(), null);
assert.equal(new AppUpdates().lastSuccess, success);
await new AppUpdates().check(true);
assert.equal(checks.length, 7, "offline attempts survive restart");
now += day;
void updates.check(true);
checkbox.click();
checks.at(-1).resolve(available);
await settle();
assert.equal(new AppUpdates().enabled, false);
assert.equal(updates.lastSuccess, success);
assert.equal(notice(), null, "opt-out ignores late results");
now += day;
window.dispatchEvent(new window.Event("focus"));
assert.equal(checks.length, 8);
stop();
await click("Check for update");
checks.at(-1).reject({ retryAt: now / 1000 + 120 });
await settle();
assert.match(status(), /GitHub's request limit/);
await new AppUpdates().check();
assert.equal(checks.length, 9, "manual retries respect the GitHub deadline");
now += 120_000;
await click("Check for update");
checks.at(-1).resolve(available);
await settle();
assert.match(status(), /Update available/);
assert.equal(updates.lastSuccess, now);
checkbox.click();
now += day;
void updates.check(true);
await click("Stable");
await click("Auto");
checks.at(-1).resolve(available);
await settle();
assert.equal(status(), "", "switching away and back invalidates the automatic check");
assert.equal(notice(), null);
await click("Beta");
now += day;
void updates.check(true);
checks.at(-1).resolve({ ...available, releaseChannel: "beta", updateChannelPreference: "beta" });
await settle();
assert.equal(updates.notice, available.latest, "dismissal is specific to the resolved channel");
checkbox.click();
await settle();
Object.defineProperty(globalThis, "localStorage", {
  get() {
    throw new Error("unavailable");
  },
});
checkbox.click();
await settle();
assert.equal(checkbox.checked, false);
assert.match(target.textContent, /Automatic checks are off/);
await click("Check for update");
checks.at(-1).resolve(available);
await settle();
assert.match(status(), /Update available/);
await unmount(sidebar);
await unmount(settings);
Date.now = realNow;
await window.happyDOM.close();
console.log("App update checks passed");
