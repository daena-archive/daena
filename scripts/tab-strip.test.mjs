import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Window } from "happy-dom";
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const root = resolve(import.meta.dirname, "..");
const outDir = resolve(root, "node_modules/.cache/tab-strip");
await build({
  configFile: false,
  publicDir: false,
  logLevel: "warn",
  plugins: [svelte({ configFile: false })],
  resolve: { alias: { $lib: resolve(root, "src/lib") } },
  build: {
    outDir,
    lib: { entry: resolve(root, "scripts/tab-strip-entry.ts"), formats: ["es"], fileName: () => "strip.js" },
  },
});

const config = JSON.parse(await readFile(resolve(root, "src-tauri/tauri.conf.json"), "utf8"));
const window = new Window({ width: config.app.windows[0].minWidth, height: 720 });
const { document } = window;
// happy-dom recalculates matches on resize without notifying change listeners.
const matchMedia = window.matchMedia.bind(window);
window.matchMedia = (query) => {
  const media = matchMedia(query);
  let matches = media.matches;
  window.addEventListener("resize", () => {
    if (media.matches === matches) return;
    matches = media.matches;
    media.dispatchEvent(new window.Event("change"));
  });
  return media;
};
Object.assign(globalThis, { window, document });
for (const key of Object.getOwnPropertyNames(window)) {
  if (!(key in globalThis)) Object.defineProperty(globalThis, key, { configurable: true, get: () => window[key] });
}
const { mount, unmount, flushSync, tick, AppSidebar, TabStrip, SplitStrips, TAB_GROUP_LIMIT } = await import(
  pathToFileURL(resolve(outDir, "strip.js")).href
);
const calls = [];
const record =
  (name) =>
  (...args) =>
    calls.push([name, ...args]);
const tabs = ["Alpha", "Beta", "Gamma"].map((title, index) => ({
  id: String(index),
  title,
  tooltip: "Lore library / " + title,
  icon: { kind: "section", section: "lore" },
  active: index === 1,
  pinned: index === 0,
}));
const props = {
  tabs,
  panelId: "panel",
  icon: () => {},
  focused: true,
  peerTabCount: 1,
  canCloseSide: true,
  canReopen: true,
  canDuplicate: () => true,
  onFocusGroup: () => {},
  onActivate: record("activate"),
  onPin: record("pin"),
  onMove: record("move"),
  onDuplicate: record("duplicate"),
  onClose: record("close"),
  onCloseOthers: record("others"),
  onCloseToRight: record("right"),
  onCloseAll: record("all"),
  onMoveToSide: async (id) => {
    calls.push(["side", id]);
    return false;
  },
  onCloseSide: record("closeSide"),
  onNew: record("new"),
  onReopen: record("reopen"),
};
const strip = mount(TabStrip, { target: document.body, props });
flushSync();
const compact = document.querySelector(".tab-narrow");
const popup = () => document.querySelector("[data-shell-popover]");
const action = (label) =>
  [...popup().querySelectorAll('[role="menuitem"]')].find((el) => el.textContent.trim() === label);
const open = () => {
  flushSync(() => compact.click());
  assert.equal(popup().dataset.shellPopover, "tab-list");
};
assert.ok(document.querySelector(".tab-strip.narrow"), "compact tabs are reachable at the desktop minimum width");
assert.equal(compact.title, tabs[1].tooltip);
assert.equal(document.querySelector("#shell-tab-0").title, tabs[0].tooltip);
for (const [label, ...expected] of [
  ["New tab", "new"],
  ["Pin tab", "pin", "1", true],
  ["Move right", "move", "1", 2],
  ["Duplicate tab", "duplicate", "1"],
  ["Close tab", "close", "1"],
  ["Close other tabs", "others", "1"],
  ["Close tabs to the right", "right", "1"],
  ["Close all tabs", "all", "1"],
  ["Reopen closed tab", "reopen"],
  ["Move to other side", "side", "1"],
  ["Close other side", "closeSide"],
]) {
  open();
  assert.equal(action("Move left").getAttribute("aria-disabled"), "true", "cannot cross the pinned boundary");
  flushSync(() => action(label).click());
  assert.deepEqual(calls.splice(0), [expected], label);
  assert.ok(!popup(), label);
  assert.ok(document.activeElement === compact, label);
}

open();
const rows = [...popup().querySelectorAll('[role="menuitemradio"]')];
assert.deepEqual(
  rows.map((row) => row.title),
  tabs.map((tab) => tab.tooltip),
);
rows[0].focus();
flushSync(() =>
  rows[0].dispatchEvent(
    new window.KeyboardEvent("keydown", { key: "F10", shiftKey: true, bubbles: true, cancelable: true }),
  ),
);
assert.equal(popup().dataset.shellPopover, "tab-menu");
assert.ok(document.activeElement === action("Unpin tab"), "focus the first available action");
flushSync(() => action("Unpin tab").click());
assert.deepEqual(calls.splice(0), [["pin", "0", false]], "manage an inactive tab without switching");

open();
const last = popup().querySelectorAll('[role="menuitemradio"]')[2];
flushSync(() => last.dispatchEvent(new window.MouseEvent("contextmenu", { bubbles: true, cancelable: true })));
assert.equal(action("Close tabs to the right").getAttribute("aria-disabled"), "true");
flushSync(() => action("Move left").click());
assert.deepEqual(calls.splice(0), [["move", "2", 1]]);

open();
flushSync(() => popup().querySelector('[role="menuitemradio"]').click());
assert.deepEqual(calls.splice(0), [["activate", "0"]]);

open();
window.happyDOM.setWindowSize({ width: 1440, height: 900 });
await tick();
await tick();
assert.ok(!popup(), "a resize dismisses the hidden button's popover");
assert.ok(!document.querySelector(".tab-strip.narrow"));
assert.equal(document.activeElement?.id, "shell-tab-1");
const wideTab = document.querySelector("#shell-tab-2");
flushSync(() => wideTab.dispatchEvent(new window.MouseEvent("contextmenu", { bubbles: true, cancelable: true })));
assert.equal(popup().dataset.shellPopover, "tab-menu");
assert.ok(!popup().querySelector('[role="menuitemradio"]'));
flushSync(() => action("Close tab").click());
assert.deepEqual(calls.splice(0), [["close", "2"]]);
assert.ok(document.activeElement === wideTab);
await unmount(strip);
window.happyDOM.setWindowSize({ width: 1180, height: 720 });
const full = Array.from({ length: TAB_GROUP_LIMIT }, (_, i) => ({
  ...tabs[1],
  id: String(i),
  active: i === TAB_GROUP_LIMIT - 1,
}));
const fullStrip = mount(TabStrip, {
  target: document.body,
  props: { ...props, tabs: full },
});
flushSync();
flushSync(() => document.querySelector(".tab-narrow").click());
assert.equal(action("New tab").getAttribute("aria-disabled"), "true");
const selected = popup().querySelector('[aria-checked="true"]');
assert.ok(
  selected && document.activeElement === selected,
  "the last active row gets focus when New tab is unavailable",
);
assert.equal(action("Move to other side").getAttribute("aria-disabled"), "false", "a full source can move out");
await unmount(fullStrip);

const fullPeer = mount(TabStrip, {
  target: document.body,
  props: { ...props, peerTabCount: TAB_GROUP_LIMIT },
});
flushSync();
flushSync(() => document.querySelector(".tab-narrow").click());
assert.equal(action("Move to other side").getAttribute("aria-disabled"), "true");
flushSync(() => action("Move to other side").click());
assert.deepEqual(calls, [], "a full destination cannot receive a move");
assert.ok(popup());
await unmount(fullPeer);

const split = mount(SplitStrips, {
  target: document.body,
  props: { callbacks: props, left: tabs.slice(0, 2), right: [{ ...tabs[2], active: true }] },
});
flushSync();
const buttons = () => [...document.querySelectorAll(".tab-narrow")];
const activateFocused = () => flushSync(() => document.activeElement.click());
buttons()[0].focus();
activateFocused();
flushSync(() => action("Move to other side").click());
await tick();
await tick();
assert.ok(document.activeElement === buttons()[1], "keyboard focus follows the moved tab to the other group");
activateFocused();
assert.deepEqual(split.status(), { active: 1, owner: 1 });
flushSync(() => action("Reopen closed tab").click());
assert.deepEqual(calls.splice(0), [["reopen", 1]]);
for (const folded of [true, false]) {
  activateFocused();
  assert.ok(popup());
  flushSync(() => split.fold(folded));
  await tick();
  assert.equal(buttons().length, folded ? 1 : 2);
  assert.ok(!popup());
  assert.deepEqual(split.status(), { active: 1, owner: null }, "a hidden menu must not consume the next Back");
  assert.ok(document.activeElement === buttons().at(-1), "focus returns to the visible right group");
}
flushSync(() => buttons()[0].click());
assert.deepEqual(split.status(), { active: 0, owner: 0 }, "activation without pointerdown claims its group");
await unmount(split);

// The two administration destinations share the rail's pointer and keyboard menu.
for (const ready of [true, false]) {
  const sidebar = mount(AppSidebar, {
    target: document.body,
    props: {
      ready,
      collapsed: true,
      workspaces: [],
      tools: [],
      recentProjects: [],
      onOpenProjectCenter: record("Project"),
      onOpenSettings: record("Settings"),
    },
  });
  flushSync();
  for (const title of ready ? ["Project", "Settings"] : ["Settings"]) {
    const button = document.querySelector('button[title="' + title + '"]');
    const context = new window.MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2 });
    flushSync(() => button.dispatchEvent(context));
    assert.ok(context.defaultPrevented);
    assert.equal(popup().getAttribute("aria-label"), "Actions for " + title);
    assert.equal(popup().querySelectorAll('[role="menuitem"]').length, ready ? 3 : 1);
    flushSync(() => action(ready ? "Open to the side" : "Open").click());
    assert.deepEqual(calls.splice(0), [[title, ready ? "side" : "current"]]);
    assert.ok(!popup());
    assert.equal(document.activeElement, button);
    if (ready) {
      flushSync(() =>
        button.dispatchEvent(new window.KeyboardEvent("keydown", { key: "F10", shiftKey: true, bubbles: true })),
      );
      flushSync(() => action("Open in new tab").click());
      assert.deepEqual(calls.splice(0), [[title, "new-tab"]]);
    }
  }
  await unmount(sidebar);
}
await window.happyDOM.close();
console.log("tab strip menu and focus checks passed");
