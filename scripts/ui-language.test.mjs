import assert from "node:assert/strict";
import { get } from "svelte/store";
import { formatUpdateMessage } from "../src/lib/appUpdate.ts";

import { en } from "../src/lib/i18n/en.ts";
import { ja } from "../src/lib/i18n/ja.ts";
import { loreFieldLabel, loreTypeLabel } from "../src/lib/i18n/lore-labels.ts";

for (const [section, fields] of Object.entries(en)) {
  for (const [key, source] of Object.entries(fields)) {
    if (!Object.hasOwn(ja[section] ?? {}, key)) {
      console.warn("Missing Japanese shell message:", section + "." + key);
      continue;
    }
    const translated = ja[section][key];
    assert.equal(typeof translated, typeof source, section + "." + key);
    if (typeof source === "string") assert.ok(translated.trim(), section + "." + key);
    if (typeof source === "function") assert.equal(translated.length, source.length, section + "." + key);
  }
}

for (const [section, fields] of Object.entries(ja)) {
  for (const key of Object.keys(fields)) {
    if (!Object.hasOwn(en[section] ?? {}, key)) console.warn("Obsolete Japanese shell message:", section + "." + key);
  }
}

const { messages, setDisplayLanguage } = await import("../src/lib/i18n/index.ts");
setDisplayLanguage("ja");
const japanese = get(messages);
assert.equal(japanese.common.settings, "設定");
const { promptDisplayName } = await import("../src/lib/ai/promptTemplates.ts");
const { formatUi, ui } = await import("../src/lib/i18n/ui.ts");
const { chronologyCount } = await import("../packages/modules/timeline/src/event-utils.ts");
assert.equal(chronologyCount(0, 0), "0 件");
assert.equal(chronologyCount(1, 0), "1 件");
assert.equal(chronologyCount(2, 3), "配置済み 2 件 · 未配置または相対年代 3 件");
// Writing sends the original label and ID without bundled metadata. Keep custom text verbatim.
const prompts = [
  { id: "rewrite", label: "Rewrite selection" },
  { id: "custom-ja", label: "選択範囲を書き換え" },
  { id: "custom-en", label: "Generate text" },
];
assert.deepEqual(
  prompts.map((item) => promptDisplayName(prompts, item, get(ui))),
  ["選択範囲を書き換え (1)", "選択範囲を書き換え (2)", "Generate text"],
);
const { manifestText, schemaLabels } = await import("../src/lib/i18n/manifest-copy.ts");
const { default: notesJa } = await import("../examples/plugins/declarative/locales/ja.json", {
  with: { type: "json" },
});
assert.equal(notesJa["Field Notes"], "観察ノート");
assert.equal(notesJa.Note, "ノート");
assert.equal(notesJa.Color, "色");
assert.equal(notesJa["Refresh notes"], "ノートを再読み込み");
const { profileComponentCopy } = await import("../src/lib/i18n/profile-copy.ts");
assert.equal(get(manifestText)("daena.lore", "template", "person", "Person"), "人物");
assert.equal(get(manifestText)("daena.lore", "template", "person", "Map"), "Map");
assert.equal(get(manifestText)("third.party", "template", "person", "Person"), "Person");
assert.equal(get(manifestText)("daena.writing", "option", "status/drafting", "drafting"), "執筆中");
assert.equal(get(manifestText)("daena.writing", "option", "custom/drafting", "drafting"), "drafting");
assert.equal(get(manifestText)("daena.houses", "metadata", "family_member_of/role", "Role"), "役割");
assert.equal(get(schemaLabels).type(null), "未分類");
assert.equal(get(manifestText)("daena.houses", "metadataOption", "family_parent_of/kind", "adoptive"), "養親");
assert.equal(profileComponentCopy("dnd", "attribute-strength", "Strength"), "筋力");
assert.equal(profileComponentCopy("dnd", "attribute-strength", "Renamed"), "Renamed");
const { presetCopy } = await import("../src/lib/i18n/profile-copy.ts");
assert.equal(presetCopy("scifi", "name", "Sci-Fi"), "SF");
assert.equal(profileComponentCopy("scifi", "resource-population", "Population"), "人口");
assert.equal(formatUi("ja", "Close {0}", "$& {0}"), "$& {0}を閉じる");
assert.equal(loreTypeLabel(japanese.loreTypes, "daena.lore:person", "Person"), "人物");
assert.equal(loreTypeLabel(japanese.loreTypes, "other:person", "Person"), "Person");
assert.equal(loreTypeLabel(japanese.loreTypes, "daena.lore:person", "Hero"), "Hero");
assert.equal(loreFieldLabel(japanese.loreFields, "occupation", "Occupation"), "職業");
assert.equal(loreFieldLabel(japanese.loreFields, "occupation", "Day job"), "Day job");
assert.equal(get(messages).projectSwitcher.removeNamedRecent("My world"), "「My world」を最近のプロジェクトから削除");
assert.equal(
  formatUpdateMessage(
    {
      current: "0.1.0",
      latest: "0.2.0-beta.1",
      newer: true,
      htmlUrl: "",
      releaseChannel: "beta",
      latestPrerelease: true,
      updateChannelPreference: "auto",
    },
    get(messages).settings,
  ),
  "アップデートがあります（0.2.0-beta.1）",
);
assert.equal(
  formatUpdateMessage(
    {
      current: "0.1.0",
      latest: "0.2.0",
      newer: true,
      htmlUrl: "",
      releaseChannel: "beta",
      latestPrerelease: true,
      updateChannelPreference: "auto",
    },
    get(messages).settings,
  ),
  "アップデートがあります（0.2.0、プレビュー版）",
);

const { formatNativeError, nativeErrorText } = await import("../src/lib/i18n/native-errors.ts");
const { friendlyError, rawErrorMessage } = await import("../src/lib/shell/errors.ts");
const codedPath = "/projects/あお {0}/project.json [project.name] name cannot be empty";
assert.equal(
  get(nativeErrorText)(codedPath),
  "/projects/あお {0}/project.json [project.name] 名前を入力してください。",
);
assert.equal(formatNativeError("en", codedPath), codedPath);
assert.equal(formatNativeError("ja", "unknown commit: branch {1}"), "コミットが見つかりません：branch {1}");
assert.equal(
  formatNativeError("ja", "relationship.self: relationship cannot target the same entity"),
  "relationship.self: 項目を自分自身に関連づけることはできません。",
);
assert.equal(formatNativeError("ja", "external-service: external diagnostic"), "external-service: external diagnostic");
assert.equal(
  formatNativeError("ja", "plugin Sea {1} version 2.0 does not satisfy ^3.0"),
  "プラグイン「Sea {1}」のバージョン 2.0 は条件 ^3.0 を満たしていません。",
);
assert.equal(
  formatNativeError("ja", "atlas.save.failed: refused to follow a symlink"),
  "atlas.save.failed: シンボリックリンクを経由した保存はできません。",
);
const inner = "atlas request ID must be a UUID";
assert.ok(
  formatNativeError("ja", "maps.physical: invalid settings: " + inner).includes(formatNativeError("ja", inner)),
);
assert.ok(formatNativeError("ja", "database error: " + inner).endsWith(inner));
const externalDiagnostic = "storm ".repeat(16000);
assert.equal(formatNativeError("ja", externalDiagnostic), externalDiagnostic);
const { default: nativeCatalog } = await import("../src/lib/i18n/native-errors.ja.json", {
  with: { type: "json" },
});
for (const [source, translation] of Object.entries(nativeCatalog)) {
  const substitute = (text) => text.replace(/\{(\d+)\}/g, (_, i) => `外部${i}値`);
  assert.equal(formatNativeError("ja", substitute(source)), substitute(translation), source);
  assert.deepEqual(
    [...translation.matchAll(/\{\d+\}/g)].map(([parameter]) => parameter).sort(),
    [...source.matchAll(/\{\d+\}/g)].map(([parameter]) => parameter).sort(),
    source,
  );
}
assert.equal(friendlyError("cannot find undefined.md"), "cannot find undefined.md");
const conflict = new Error("entity revision conflict: expected abc, current xyz");
assert.match(friendlyError(conflict), /編集開始時：abc、現在：xyz/);
assert.equal(rawErrorMessage(conflict), conflict.message);

const { listenForPluginLanguage, translatePluginText } = await import("../packages/modules/plugin-i18n.ts");
globalThis.window = new EventTarget();
globalThis.document = { documentElement: { lang: "en" }, title: "" };
window.__DAENA_DISPLAY_LANGUAGE__ = "ja";
listenForPluginLanguage("World graph");
assert.equal(document.title, "世界の関係図");
const { translatePluginText: linguistics } = await import("../packages/modules/language/src/i18n.ts");
assert.equal(translatePluginText("Person"), "人物");
assert.equal(linguistics("Person"), "人称");
assert.equal(linguistics("Clear search"), translatePluginText("Clear search"));
assert.equal(
  translatePluginText("Displayed on the {calendar} calendar", { calendar: "Haru {1}" }),
  "表示する暦：Haru {1}",
);
assert.equal(translatePluginText("Hello {toString} {constructor}", {}), "Hello {toString} {constructor}");
window.__DAENA_DISPLAY_LANGUAGE__ = "en";
window.dispatchEvent(new Event("daena:language"));
assert.equal(document.documentElement.lang, "en");
assert.equal(document.title, "World graph");
assert.equal(linguistics("Person"), "Person");
assert.equal(
  translatePluginText("Displayed on the {calendar} calendar", { calendar: "Haru" }),
  "Displayed on the Haru calendar",
);

console.log("Japanese shell, plugin and native message checks passed");
