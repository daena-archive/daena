import assert from "node:assert/strict";
import { get } from "svelte/store";
import { en, withEnglishFallback } from "../src/lib/i18n/en.ts";
import { attachmentSummary } from "../src/lib/externalImportDisplay.ts";

// A developer can add, remove or rename English fields and change formatters independently.
const english = {
  menu: {
    back: "Back",
    renamed: "New label",
    title: "New title",
    close: (name) => "Close " + name,
    count: (value, unit) => value + " " + unit,
    cancel: "Cancel",
  },
  added: { label: "Added" },
};
const partial = withEnglishFallback(english, {
  menu: {
    back: "Translated",
    removed: "Old label",
    title: () => "Old title",
    close: "Old text",
    count: (value) => String(value),
    cancel: " ",
  },
  obsolete: { label: "Unused" },
});
assert.deepEqual(partial, { ...english, menu: { ...english.menu, back: "Translated" } });
assert.equal(english.menu.back, "Back");
assert.equal(partial.menu.close("draft"), "Close draft");
assert.equal(partial.menu.count(2, "items"), "2 items");

const storageKey = "daena:display-language";
let stored = "unsupported";
Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (key) => (key === storageKey ? stored : null),
    setItem: (key, value) => {
      assert.equal(key, storageKey);
      stored = value;
    },
  },
});

const { displayLanguage, languageOptions, messages, setDisplayLanguage } = await import("../src/lib/i18n/index.ts");
assert.equal(get(displayLanguage), "en");
assert.equal(get(messages), en);
assert.equal(languageOptions.find((option) => option.value === "ja")?.status, "alpha");

const seen = [];
const unsubscribe = messages.subscribe((catalog) => seen.push(catalog));
setDisplayLanguage("ja");
assert.deepEqual(seen, [en, get(messages)]);
assert.notEqual(get(messages), en);
unsubscribe();
assert.equal(stored, "ja");

const { formatUi } = await import("../src/lib/i18n/ui.ts");
assert.equal(formatUi("ja", undefined), "");
assert.equal(formatUi("ja", "Untranslated action for {0}", "朝 {0}"), "Untranslated action for 朝 {0}");

// Simulate a copy edit with no catalog entry. Each count must still be grammatical on its own.
const missing = (source, ...values) => formatUi("ja", "Draft: " + source, ...values);
assert.equal(attachmentSummary(0, 0, missing), "Draft: 0 attachments");
assert.equal(attachmentSummary(1, 0, missing), "Draft: 1 attachment");
assert.equal(attachmentSummary(2, 0, missing), "Draft: 2 attachments");
assert.equal(attachmentSummary(1, 2, missing), "Draft: 1 attachment added · 2 reused");

const { compileNativeCatalog } = await import("../src/lib/i18n/native-errors.ts");
const reorderedCatalog = compileNativeCatalog({
  "Second {1} before {0}": "{0} の後に {1}",
  "Only second {1} here": "2番目は {1}",
});
assert.equal(reorderedCatalog("Second beta before alpha"), "alpha の後に beta");
assert.equal(reorderedCatalog("Only second gamma here"), "2番目は gamma");

// Package catalogs stay scoped even when packages share English labels.
const { manifestText, setPackageLocalizations, schemaLabels } = await import("../src/lib/i18n/manifest-copy.ts");
const { default: notes } = await import("../examples/plugins/declarative/manifest.json", { with: { type: "json" } });
const notesJa = { [notes.name]: "観察ノート", Note: "ノート", Color: "色", "Refresh notes": "ノートを再読み込み" };
const installedNotes = structuredClone(notes);
installedNotes.schemas[0].entityTypes[0].id = notes.id + ":note";
const otherNotes = { ...notes, id: "other.plugin" };
setPackageLocalizations([
  { id: notes.id, localization: { source: installedNotes, catalogs: { ja: notesJa } } },
  { id: otherNotes.id, localization: { source: otherNotes, catalogs: { ja: { Color: "表示色" } } } },
]);
assert.equal(get(manifestText)(notes.id, "type", notes.id + ":note", "Note"), "ノート");
assert.equal(get(manifestText)(notes.id, "module", notes.id, notes.name), "観察ノート");
assert.equal(get(manifestText)(notes.id, "field", "color", "Color"), "色");
assert.equal(
  get(manifestText)(notes.id, "field", "color", "Note"),
  "Note",
  "preserve a project override even if it is a catalog key",
);
assert.equal(get(manifestText)(notes.id, "component", "notes/refresh", "Refresh notes"), "ノートを再読み込み");
assert.equal(get(manifestText)("other.plugin", "field", "color", "Color"), "表示色");
assert.equal(get(schemaLabels).type(notes.id + ":note"), "ノート");
assert.equal(get(schemaLabels).type("other.plugin:note"), "Note", "an untranslated type keeps its own package label");
assert.equal(get(schemaLabels).type("uninstalled:travel-log"), "Travel Log");
setDisplayLanguage("en");
assert.equal(get(schemaLabels).type(notes.id + ":note"), "Note");
assert.equal(get(manifestText)(notes.id, "field", "color", "Color"), "Color");
setDisplayLanguage("ja");
setPackageLocalizations([]);
assert.equal(get(manifestText)(notes.id, "field", "color", "Color"), "Color", "uninstalled plugin");

// Load a fresh store as the app would on restart.
const restarted = await import("../src/lib/i18n/index.ts?restart");
assert.equal(get(restarted.displayLanguage), "ja");
restarted.setDisplayLanguage("en");
assert.equal(get(restarted.messages), en);
assert.equal(stored, "en");

Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  get() {
    throw new Error("Storage unavailable");
  },
});
const ephemeral = await import("../src/lib/i18n/index.ts?unavailable");
assert.equal(get(ephemeral.displayLanguage), "en");
ephemeral.setDisplayLanguage("ja");
assert.equal(get(ephemeral.displayLanguage), "ja");

// A detached plugin uses the host language even when local storage is unavailable.
const { listenForPluginLanguage, translatePluginText } = await import("../packages/modules/plugin-i18n.ts");
globalThis.window = new EventTarget();
globalThis.document = { documentElement: { lang: "en" }, title: "" };
window.__DAENA_DISPLAY_LANGUAGE__ = "ja";
listenForPluginLanguage("Example untranslated title");
assert.equal(document.documentElement.lang, "ja");
assert.equal(document.title, "Example untranslated title");
assert.equal(
  translatePluginText("Untranslated action for {name}", { name: "朝 {name}" }),
  "Untranslated action for 朝 {name}",
);
window.__DAENA_DISPLAY_LANGUAGE__ = "en";
window.dispatchEvent(new Event("daena:language"));
assert.equal(document.documentElement.lang, "en");

const { createPluginI18n, translatePluginMessage } = await import("../packages/plugin-sdk/dist/index.js");
assert.equal(translatePluginMessage({ "ja-jp": { Note: " " }, ja: { Note: "ノート" } }, "ja-JP", "Note"), "ノート");
assert.equal(translatePluginMessage({ ja: { Note: "" } }, "ja", "Note"), "Note");
window.__DAENA_PLUGIN_CATALOGS__ = { ja: { "Open {name}": "{name}を開く" } };
const pluginUi = createPluginI18n();
const pluginLabels = [];
const stop = pluginUi.subscribe(() => pluginLabels.push(pluginUi.t("Open {name}", { name: "{name} $&" })));
window.__DAENA_DISPLAY_LANGUAGE__ = "ja-JP";
window.dispatchEvent(new Event("daena:language"));
window.dispatchEvent(new Event("daena:language"));
stop();
window.__DAENA_DISPLAY_LANGUAGE__ = "en";
window.dispatchEvent(new Event("daena:language"));
assert.deepEqual(pluginLabels, ["Open {name} $&", "{name} $&を開く"]);
assert.equal(pluginUi.t("constructor"), "constructor");
assert.equal(translatePluginMessage({ ja: { label: "親" }, "ja-jp": { label: "地域" } }, "ja-JP", "label"), "地域");
console.log("English fallback, language switching, storage and SDK checks passed");
