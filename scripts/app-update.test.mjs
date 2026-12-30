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
const installs = [];
const tickets = [];
const aborted = [];
const finished = [];
let allowInstall = false;
let prepare = async () => true;
let rejectInstall;
let rejectPrepare;
let confirmations = 0;
const host = {
  projectRoot: () => "/test/project",
  confirm: async (tag) => {
    confirmations++;
    assert.equal(tag, available.latest);
    return allowInstall;
  },
  prepare: () => prepare(),
  finish: (closed) => finished.push(closed),
};
const updates = new AppUpdates(host);
const checks = [];
const opened = [];
const downloads = [];
const cancellations = [];
let failOpen = true;
window.__TAURI_INTERNALS__ = {
  transformCallback: () => 1,
  invoke(command, args) {
    if (command === "app_prepare_update") {
      assert.deepEqual(Object.keys(args), ["id"]);
      if (rejectPrepare) return Promise.reject(rejectPrepare);
      return Promise.resolve("ticket-" + tickets.push(args.id));
    }
    if (command === "app_cancel_install") {
      aborted.push(args.ticket);
      return Promise.resolve();
    }
    if (command === "app_install_update") {
      installs.push(args);
      return rejectInstall ? Promise.reject(rejectInstall) : Promise.resolve();
    }
    if (command === "app_download_update") {
      assert.deepEqual(Object.keys(args), ["id", "progress"]);
      return new Promise((resolve, reject) => downloads.push({ ...args, resolve, reject }));
    }
    if (command === "app_cancel_update") {
      cancellations.push(args);
      return Promise.resolve(args.retry ? "retry-" + args.id : null);
    }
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
let settings = mount(Settings, {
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
button("Check for update").focus();
await click("Check for update");
assert.equal(button("Checking…").getAttribute("aria-disabled"), "true");
assert.equal(document.activeElement, button("Checking…"));
await click("Checking…");
await click("Open download page");
assert.equal(checks.length, 1, "a pending check cannot be started twice");
assert.equal(opened.length, 0);
await click("Stable");
await click("Auto");
await click("Check for update");
checks[0].reject("Expired check");
await settle();
assert.equal(status(), "");
assert.equal(button("Checking…").getAttribute("aria-disabled"), "true");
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
assert.equal(downloads.length, 0);
const offer = { ...available, download: { kind: "available", id: "opaque" } };
await click("Check for update");
checks.at(-1).resolve(structuredClone(offer));
await settle();
assert.match(target.textContent, /Project Center → Data & recovery/);
assert.equal(downloads.length, 0, "checking never fetches an installer");
const live = () => target.querySelector(".transfer-status[role=status][aria-atomic=true]");
const transferStatus = live();
await click("Download update");
void updates.download();
assert.equal(downloads.length, 1);
assert.equal(downloads[0].id, "opaque");
const before = checks.length;
now += day;
await updates.check(true);
assert.equal(checks.length, before, "scheduled checks cannot replace a transfer");
downloads[0].progress.onmessage({ received: 1e6, total: null, verifying: false });
await settle();
assert.equal(target.querySelector("progress").hasAttribute("value"), false);
assert.match(target.textContent, /1 MB/);
assert.equal(live(), transferStatus);
assert.equal(live().textContent.trim(), "Downloading update…");
downloads[0].progress.onmessage({ received: 26e6, total: null, verifying: false });
await settle();
assert.match(live().textContent, /25 MB/);
assert.match(target.querySelector(".transfer").textContent, /26 MB/);
await unmount(settings);
downloads[0].progress.onmessage({ received: 2e6, total: 4e6, verifying: false });
settings = mount(Settings, { target, props });
await settle();
assert.match(target.textContent, /50%/);
const lastAnnouncement = live().textContent;
assert.match(lastAnnouncement, /50%/);
downloads[0].progress.onmessage({ received: 2.3e6, total: 4e6, verifying: false });
await settle();
assert.equal(live().textContent, lastAnnouncement);
assert.match(target.querySelector(".transfer").textContent, /57%/);
setDisplayLanguage("ja");
await settle();
assert.match(live().textContent, /ダウンロード中.*50%/);
setDisplayLanguage("en");
await settle();
assert.equal(button("Check for update").disabled, true);
await click("View release");
assert.equal(opened.at(-1), available.htmlUrl);
await click("Cancel");
assert.deepEqual(cancellations.at(-1), { id: "opaque", retry: true });
await click("Retry");
assert.equal(downloads[1].id, "retry-opaque");
downloads[0].resolve(available.latest);
downloads[1].reject("network");
await settle();
assert.match(target.textContent, /Download interrupted/);
await click("Retry");
downloads[2].progress.onmessage({ received: 4, total: 4, verifying: true });
await settle();
assert.match(target.textContent, /Verifying update/);
assert.equal(live().textContent.trim(), "Verifying update…");
downloads[2].resolve(available.latest);
await settle();
await unmount(settings);
settings = mount(Settings, { target, props });
await settle();
assert.match(target.textContent, /v0.1.0-beta.2 downloaded and verified/);
assert.equal(button("Check for update").disabled, true);
await click("Install and restart");
assert.equal(tickets.length, 0, "Later keeps the verified download available");
assert.equal(updates.transfer, "verified");
allowInstall = true;
rejectPrepare = { kind: "otherInstance" };
prepare = () => assert.fail("preflight must stop before editor teardown");
await click("Install and restart");
assert.match(target.textContent, /Close other copies of Daena/);
assert.equal(updates.transfer, "verified");
assert.equal(tickets.length, 0);
rejectPrepare = null;
let answer;
prepare = () => new Promise((resolve) => (answer = resolve));
await click("Install and restart");
void updates.install();
void updates.discard();
await settle();
assert.equal(confirmations, 3, "duplicate clicks cannot start a second confirmation");
assert.equal(installs.length, 0, "wait for the last editor");
answer(false);
await settle();
assert.deepEqual(aborted, ["ticket-1"]);
assert.equal(installs.length, 0);
assert.match(target.textContent, /Installation stopped/);
prepare = async () => true;
rejectInstall = { kind: "close", message: "Checkpoint conflict" };
await click("Install and restart");
assert.deepEqual(installs.at(-1), { ticket: "ticket-2", projectRoot: "/test/project" });
assert.equal(finished.at(-1), false);
assert.equal(updates.transfer, "verified");
assert.match(status(), /Checkpoint conflict/);
rejectInstall = { kind: "otherInstance" };
await click("Install and restart");
assert.equal(finished.at(-1), false, "another instance blocks installation before teardown");
assert.equal(updates.transfer, "verified");
assert.match(target.textContent, /Close other copies of Daena/);
setDisplayLanguage("ja");
await settle();
assert.match(target.textContent, /ほかの Daena ウィンドウ/);
setDisplayLanguage("en");
await settle();
rejectInstall = { kind: "handoff" };
await click("Install and restart");
assert.equal(finished.at(-1), true, "after teardown the launcher must be usable");
assert.match(target.textContent, /download it manually/);
assert.equal(button("Install and restart"), undefined);
assert.equal(button("View release").disabled, false);
rejectInstall = null;
const launcher = new AppUpdates({ ...host, projectRoot: () => null });
launcher.result = structuredClone(offer);
launcher.transfer = "verified";
await launcher.install();
await launcher.install();
assert.equal(installs.length, 4);
assert.deepEqual(installs.at(-1), { ticket: "ticket-5", projectRoot: null });
assert.equal(launcher.installing, true, "no more clicks while restart is queued");
updates.transfer = "verified";
updates.installError = "";
await settle();
button("Discard download").focus();
await click("Discard download");
assert.equal(document.activeElement, button("Download update"));
await click("Download update");
await click("Stable");
await click("Beta");
assert.equal(cancellations.at(-1).retry, false);
downloads.at(-1).resolve(available.latest);
await settle();
assert.equal(updates.result, null);
assert.equal(updates.transfer, "idle");
for (const failure of ["verification", "version mismatch"]) {
  await click("Check for update");
  checks.at(-1).resolve(structuredClone(offer));
  await settle();
  button("Download update").focus();
  await click("Download update");
  const automatic = target.querySelector(".automatic input");
  if (failure !== "verification") automatic.focus();
  if (failure === "verification") downloads.at(-1).reject(failure);
  else downloads.at(-1).resolve("v9.9.9");
  await settle();
  assert.match(target.textContent, /couldn’t verify/);
  assert.equal(button("Retry"), undefined);
  assert.equal(button("Download update"), undefined);
  assert.equal(button("View release").disabled, false);
  assert.equal(document.activeElement, failure === "verification" ? button("View release") : automatic);
}
for (const kind of ["unsupported", "missing"]) {
  await click("Check for update");
  checks.at(-1).resolve({ ...available, download: { kind } });
  await settle();
  assert.match(target.textContent, /View the release/);
  assert.equal(button("Download update"), undefined);
}
const remountedCheckbox = target.querySelector(".automatic input");
remountedCheckbox.click();
await settle();
Object.defineProperty(globalThis, "localStorage", {
  get() {
    throw new Error("unavailable");
  },
});
remountedCheckbox.click();
await settle();
assert.equal(remountedCheckbox.checked, false);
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
