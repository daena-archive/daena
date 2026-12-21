import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { historyShortcutForKey } from "../packages/modules/history-shortcuts.ts";
import {
  TAB_SHORTCUTS as shellShortcuts,
  isTabShortcut,
  captureTabGroupShortcut as shellGroupKey,
  tabShortcutForKey as shellForKey,
} from "../src/lib/navigation/tab-shortcuts.ts";
import {
  TAB_SHORTCUTS as writingShortcuts,
  captureTabGroupShortcut as writingGroupKey,
  tabShortcutForKey as writingForKey,
} from "../packages/modules/writing/src/plugin-protocol.ts";
import {
  TAB_SHORTCUTS as languageShortcuts,
  captureTabGroupShortcut as languageGroupKey,
  tabShortcutForKey as languageForKey,
} from "../packages/modules/language/src/plugin-protocol.ts";
import {
  TAB_SHORTCUTS as loreShortcuts,
  captureTabGroupShortcut as loreGroupKey,
  tabShortcutForKey as loreForKey,
} from "../packages/modules/lore/src/tab-shortcuts.ts";
import {
  TAB_SHORTCUTS as timelineShortcuts,
  captureTabGroupShortcut as timelineGroupKey,
  tabShortcutForKey as timelineForKey,
} from "../packages/modules/timeline/src/tab-shortcuts.ts";

const base = { metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, repeat: false };
const press = (key, mods = {}) => ({ ...base, key, ...mods });

for (const [key, shortcut] of [
  ["ArrowLeft", "history-back"],
  ["ArrowRight", "history-forward"],
]) {
  const event = press(key, { altKey: true });
  assert.equal(historyShortcutForKey(event), shortcut);
  assert.equal(historyShortcutForKey({ ...event, repeat: true }), shortcut);
  for (const extra of ["defaultPrevented", "isComposing", "metaKey", "ctrlKey", "shiftKey"])
    assert.equal(historyShortcutForKey({ ...event, [extra]: true }), null);
  assert.equal(historyShortcutForKey(press(key)), null);
}
assert.equal(historyShortcutForKey(press("ArrowUp", { altKey: true })), null);
const previousElement = globalThis.Element;
const previousDocument = globalThis.document;
globalThis.Element = class {
  constructor(ancestor) {
    this.ancestor = ancestor;
  }
  closest(selector) {
    return selector.split(", ").includes(this.ancestor) ? this : null;
  }
};
try {
  for (const ancestor of [
    "input",
    "textarea",
    "select",
    '[contenteditable]:not([contenteditable="false"])',
    "dialog[open]",
    '[aria-modal="true"]',
  ]) {
    const target = new Element(ancestor);
    assert.equal(historyShortcutForKey(press("ArrowLeft", { altKey: true, target })), null, ancestor);
  }
  assert.equal(
    historyShortcutForKey(press("ArrowRight", { altKey: true, target: new Element("canvas") })),
    "history-forward",
  );
  // Sound charts and Add from Sounds leave focus on the button behind the dialog.
  const target = new Element("button");
  for (const selector of ['[aria-modal="true"]', "dialog[open]"]) {
    let visible = true;
    globalThis.document = {
      querySelectorAll: (query) => (query.includes(selector) ? [{ getClientRects: () => (visible ? [{}] : []) }] : []),
    };
    for (const key of ["ArrowLeft", "ArrowRight"]) {
      assert.equal(historyShortcutForKey(press(key, { altKey: true, target })), null, selector);
    }
    visible = false;
    assert.equal(
      historyShortcutForKey(press("ArrowLeft", { altKey: true, target })),
      "history-back",
      "a hidden pane's dialog must not block navigation",
    );
  }
} finally {
  globalThis.Element = previousElement;
  if (previousDocument === undefined) delete globalThis.document;
  else globalThis.document = previousDocument;
}

/** [press, macOS result, Windows/Linux result]. Null means the keydown path does not handle it. */
const rows = [
  // The macOS Window menu owns these chords, including when a plugin has focus.
  [press("\\", { metaKey: true }), null, null],
  [press("\\", { ctrlKey: true }), null, "tab-move-to-side"],
  [press("\\", { ctrlKey: true, repeat: true }), null, null],
  [press("\\", { ctrlKey: true, shiftKey: true }), null, null],
  [press("\\", { ctrlKey: true, altKey: true }), null, null],
  [press("\\", { ctrlKey: true, metaKey: true }), null, null],
  [press("\\", { altKey: true }), null, null],
  [press("ArrowLeft", { metaKey: true, altKey: true }), null, null],
  [press("ArrowRight", { metaKey: true, altKey: true }), null, null],
  [press("ArrowLeft", { ctrlKey: true, altKey: true }), null, "tab-focus-left"],
  [press("ArrowRight", { ctrlKey: true, altKey: true }), null, "tab-focus-right"],
  [press("ArrowRight", { ctrlKey: true, altKey: true, repeat: true }), null, null],
  [press("ArrowLeft", { ctrlKey: true, altKey: true, shiftKey: true }), null, null],
  [press("ArrowLeft", { ctrlKey: true, altKey: true, metaKey: true }), null, null],
  [press("ArrowLeft", { ctrlKey: true }), null, null],
  [press("ArrowLeft", { altKey: true }), null, null],
  [press("ArrowRight", { altKey: true }), null, null],
  [press("ArrowUp", { ctrlKey: true, altKey: true }), null, null],
  [press("t", { metaKey: true }), null, null],
  [press("w", { metaKey: true }), null, null],
  [press("t", { metaKey: true, shiftKey: true }), null, null],
  [press("T", { metaKey: true, shiftKey: true }), null, null],
  [press("1", { metaKey: true }), "tab-1", null],
  [press("8", { metaKey: true }), "tab-8", null],
  [press("9", { metaKey: true }), "tab-last", null],
  [press("1", { metaKey: true, shiftKey: true }), null, null],
  [press("1", { metaKey: true, repeat: true }), null, null],
  [press("t", { metaKey: true, repeat: true }), null, null],
  [press("t", { metaKey: true, ctrlKey: true }), null, null],
  [press("]", { metaKey: true, shiftKey: true }), null, null],
  [press("Tab", { ctrlKey: true }), "tab-next", "tab-next"],
  [press("Tab", { ctrlKey: true, shiftKey: true }), "tab-previous", "tab-previous"],
  [press("Tab", { ctrlKey: true, repeat: true }), "tab-next", "tab-next"],
  [press("Tab", { ctrlKey: true, shiftKey: true, repeat: true }), "tab-previous", "tab-previous"],
  [press("Tab", { ctrlKey: true, metaKey: true }), null, null],
  [press("Tab", { ctrlKey: true, altKey: true }), null, null],
  [press("PageDown", { ctrlKey: true }), null, "tab-next"],
  [press("PageUp", { ctrlKey: true }), null, "tab-previous"],
  [press("PageDown", { ctrlKey: true, repeat: true }), null, "tab-next"],
  [press("PageUp", { ctrlKey: true, repeat: true }), null, "tab-previous"],
  [press("PageDown", { ctrlKey: true, shiftKey: true }), null, null],
  [press("PageDown", { ctrlKey: true, altKey: true }), null, null],
  [press("PageDown", { metaKey: true }), null, null],
  [press("t", { ctrlKey: true }), null, "tab-new"],
  [press("T", { ctrlKey: true }), null, "tab-new"],
  [press("w", { ctrlKey: true }), null, "tab-close"],
  [press("W", { ctrlKey: true }), null, "tab-close"],
  [press("t", { ctrlKey: true, shiftKey: true }), null, "tab-reopen"],
  [press("T", { ctrlKey: true, shiftKey: true }), null, "tab-reopen"],
  [press("t", { ctrlKey: true, repeat: true }), null, null],
  [press("w", { ctrlKey: true, repeat: true }), null, null],
  [press("t", { ctrlKey: true, shiftKey: true, repeat: true }), null, null],
  [press("1", { ctrlKey: true }), null, "tab-1"],
  [press("8", { ctrlKey: true }), null, "tab-8"],
  [press("9", { ctrlKey: true }), null, "tab-last"],
  [press("0", { ctrlKey: true }), null, null],
  [press("1", { ctrlKey: true, shiftKey: true }), null, null],
  [press("1", { ctrlKey: true, repeat: true }), null, null],
  [press("1", { ctrlKey: true, metaKey: true }), null, null],
  [press("t", { ctrlKey: true, altKey: true }), null, null],
  [press("w", { ctrlKey: true, altKey: true }), null, null],
  [press("1", { altKey: true, metaKey: true }), null, null],
  [press("1"), null, null],
  [press("9"), null, null],
  [press("t"), null, null],
  [press("w"), null, null],
  [press("k", { metaKey: true }), null, null],
  [press("k", { ctrlKey: true }), null, null],
  [press("n", { ctrlKey: true }), null, null],
  [press("Tab"), null, null],
  [press("a", { metaKey: true, code: "Digit1" }), null, null],
  [press("!", { metaKey: true, code: "Digit1" }), null, null],
];

assert.deepEqual(writingShortcuts, shellShortcuts, "Writing's tab shortcut list matches the shell");
assert.deepEqual(languageShortcuts, shellShortcuts, "Language's tab shortcut list matches the shell");
assert.deepEqual(loreShortcuts, shellShortcuts, "Lore's tab shortcut list matches the shell");
assert.deepEqual(timelineShortcuts, shellShortcuts, "Timeline's tab shortcut list matches the shell");

// The host's forwarder keeps its own list (src-tauri/src/transfer.rs TAB_SHORTCUT_IDS).
const transferSource = readFileSync(new URL("../src-tauri/src/transfer.rs", import.meta.url), "utf8");
const rustList = transferSource.match(/const TAB_SHORTCUT_IDS: &\[&str\] = &\[([^\]]*)\];/);
assert.ok(rustList, "transfer.rs declares TAB_SHORTCUT_IDS");
assert.deepEqual(
  [...rustList[1].matchAll(/"([^"]+)"/g)].map((match) => match[1]),
  [...shellShortcuts],
  "the host's forwarded shortcut ids match the shell",
);

for (const name of shellShortcuts) assert.equal(isTabShortcut(name), true, name);
assert.equal(isTabShortcut("tab-9"), false);
assert.equal(isTabShortcut("tab-0"), false);
assert.equal(isTabShortcut("quick-open"), false);
assert.equal(isTabShortcut("TAB-NEW"), false);
assert.equal(isTabShortcut(""), false);
assert.equal(isTabShortcut(1), false);
assert.equal(isTabShortcut(undefined), false);

for (const isMac of [true, false]) {
  for (const [input, onMac, onOther] of rows) {
    const expected = isMac ? onMac : onOther;
    const label = `${isMac ? "mac" : "other"} ${JSON.stringify(input)}`;
    const shell = shellForKey(input, isMac);
    assert.equal(shell, expected, label);
    // Capture only the new chords. Existing shortcuts keep their bubbling listeners.
    const groupKey = ["tab-move-to-side", "tab-focus-left", "tab-focus-right"].includes(expected) ? expected : null;
    const heldChord =
      input.repeat &&
      ["tab-move-to-side", "tab-focus-left", "tab-focus-right"].includes(
        shellForKey({ ...input, repeat: false }, isMac),
      );
    for (const capture of [shellGroupKey, writingGroupKey, languageGroupKey, loreGroupKey, timelineGroupKey]) {
      const calls = [];
      const event = {
        ...input,
        preventDefault: () => calls.push("prevent"),
        stopPropagation: () => calls.push("stop"),
      };
      assert.equal(capture(event, isMac), groupKey, "capture: " + label);
      assert.deepEqual(calls, groupKey || heldChord ? ["prevent", "stop"] : [], "consumed: " + label);
    }
    assert.equal(writingForKey(input, isMac), shell, `writing agrees: ${label}`);
    assert.equal(languageForKey(input, isMac), shell, `language agrees: ${label}`);
    assert.equal(loreForKey(input, isMac), shell, `lore agrees: ${label}`);
    assert.equal(timelineForKey(input, isMac), shell, `timeline agrees: ${label}`);
  }
}

console.log("tab shortcuts: ok");
