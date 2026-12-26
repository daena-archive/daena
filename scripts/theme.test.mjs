import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import vm from "node:vm";

import { BUILTIN_THEME_TOKENS, THEME_TOKEN_IDS } from "../packages/plugin-sdk/src/generated.ts";
import { applyPluginAppearance, hostHasFeature } from "../packages/plugin-sdk/dist/theme.js";
import {
  applyThemePreference,
  cacheThemePackTokens,
  cacheThemePreference,
  collectInstalledThemePacks,
  normalizeThemePackRef,
  normalizeThemePreference,
  overlayForThemePack,
  readCachedThemePackTokens,
  readCachedThemePreference,
  resolveAppliedTokens,
  resolveBuiltinTokens,
  resolveTheme,
  resolvedPackTokenCache,
} from "../src/lib/theme.ts";

assert.equal(normalizeThemePreference("dark"), "dark");
assert.equal(normalizeThemePreference("sepia"), "system");
assert.equal(resolveTheme("system", true), "dark");
assert.equal(resolveTheme("system", false), "light");
assert.equal(resolveTheme("light", true), "light");

const values = new Map();
const storage = {
  getItem: (key) => values.get(key) ?? null,
  setItem: (key, value) => values.set(key, value),
  removeItem: (key) => values.delete(key),
};
assert.equal(readCachedThemePreference(storage), "system");
cacheThemePreference("dark", storage);
assert.equal(readCachedThemePreference(storage), "dark");

function themeRoot() {
  const properties = new Map();
  return {
    dataset: {},
    properties,
    style: {
      colorScheme: "",
      setProperty(name, value) {
        properties.set(name, value);
      },
      removeProperty(name) {
        properties.delete(name);
      },
    },
  };
}

const root = themeRoot();
assert.equal(applyThemePreference("system", root, true), "dark");
assert.deepEqual(root.dataset, { theme: "dark", themePreference: "system" });
assert.equal(root.style.colorScheme, "dark");
for (const id of THEME_TOKEN_IDS) {
  assert.equal(root.properties.get(`--${id}`), BUILTIN_THEME_TOKENS.dark[id]);
}

const lightTokens = resolveBuiltinTokens("light");
assert.equal(lightTokens.canvas, "#f7f6f2");
assert.equal(Object.keys(lightTokens).length, THEME_TOKEN_IDS.length);

assert.deepEqual(normalizeThemePackRef({ pluginId: "com.example.skins", themeId: "parchment" }), {
  pluginId: "com.example.skins",
  themeId: "parchment",
});
assert.equal(normalizeThemePackRef({ pluginId: "", themeId: "parchment" }), null);

const packs = collectInstalledThemePacks([
  {
    id: "com.example.skins",
    name: "Skins",
    themes: [
      { id: "parchment", name: "Parchment", tokens: { light: { accent: "#aa7744" }, dark: { accent: "#c58a4a" } } },
    ],
  },
]);
assert.equal(packs.length, 1);
assert.equal(
  collectInstalledThemePacks([
    {
      id: "com.example.skins",
      name: "Skins",
      themes: [{ id: "broken", name: "Broken", tokens: { dark: { accent: "#c58a4a" } } }],
    },
  ]).length,
  0,
);
assert.equal(overlayForThemePack(packs, { pluginId: "com.example.skins", themeId: "missing" }, "light"), null);
assert.equal(
  overlayForThemePack(packs, { pluginId: "com.example.skins", themeId: "parchment" }, "light").accent,
  "#aa7744",
);
assert.equal(resolveAppliedTokens("light", { accent: "#aa7744" }).accent, "#aa7744");
// Packs that predate `accent-text` still resolve; the id fills from the builtin map.
assert.equal(resolveAppliedTokens("light", { accent: "#aa7744" })["accent-text"], "#8f5e31");
assert.equal(resolveAppliedTokens("dark", { accent: "#c58a4a" })["accent-text"], "#d7a25c");
assert.equal(resolveAppliedTokens("light", { ink: "#fffefa", surface: "#fffefa" }).ink, BUILTIN_THEME_TOKENS.light.ink);

const overlayRoot = themeRoot();
applyThemePreference("light", overlayRoot, false, { accent: "#aa7744" });
assert.equal(overlayRoot.properties.get("--accent"), "#aa7744");
applyThemePreference("light", overlayRoot, false, { ink: "#fffefa", surface: "#fffefa" });
assert.equal(overlayRoot.properties.get("--ink"), BUILTIN_THEME_TOKENS.light.ink);

// A valid token map need not provide a usable button or link pair.
const role = (name) => overlayRoot.properties.get(`--${name}`);
assert.equal(role("action-bg"), "#365342");
assert.equal(role("action-ink"), "#fffefa");
assert.equal(role("link-ink"), "#365342");
assert.notEqual(role("selection-bg"), role("surface"));
applyThemePreference("light", overlayRoot, false, { "accent-dark": "#717171" });
assert.equal(role("link-ink"), "#717171");
assert.equal(role("selection-bg"), role("surface"), "avoid a tint that would obscure selected text");
applyThemePreference("system", overlayRoot, true);
assert.equal(role("action-bg"), "#abd4ae");
assert.equal(role("action-ink"), "#25251f");
assert.equal(role("link-ink"), "#abd4ae");
applyThemePreference("dark", overlayRoot, true, {
  "accent-dark": "#efb2f2",
  "on-bright-accent": "#fff",
  "ink-soft": "#131f1b",
  "ink-faint": "#00000000",
});
assert.equal(role("action-bg"), "#efb2f2");
assert.equal(role("action-ink"), role("surface"));
assert.equal(role("secondary-ink"), role("ink"));
assert.equal(role("control-border"), role("ink"));
applyThemePreference("light", overlayRoot, false, { "accent-dark": "#747474" });
assert.equal(role("action-bg"), "#747474");
assert.equal(role("link-ink"), role("ink"), "readable on the button but too faint on the canvas");
applyThemePreference("light", overlayRoot, false, { "accent-dark": "#ffffff00", danger: "#fff" });
assert.equal(role("action-bg"), role("ink"));
assert.equal(role("action-ink"), role("surface"));
assert.equal(role("link-ink"), role("ink"));
assert.equal(role("unavailable-ink"), role("ink"));
applyThemePreference("dark", overlayRoot, false, { ink: "#123", surface: "#123" });
assert.equal(role("action-bg"), "#abd4ae", "invalid pack falls back without stale roles");

const pluginRoot = themeRoot();
applyPluginAppearance({ preference: "dark", resolved: "dark", tokens: BUILTIN_THEME_TOKENS.dark }, pluginRoot);
assert.equal(pluginRoot.dataset.theme, "dark");
assert.equal(pluginRoot.properties.get("--canvas"), BUILTIN_THEME_TOKENS.dark.canvas);
const staleRoot = themeRoot();
staleRoot.style.setProperty("--ink", "#ffffff");
applyPluginAppearance(
  { preference: "light", resolved: "light", tokens: { ...BUILTIN_THEME_TOKENS.light, ink: "#12345" } },
  staleRoot,
);
assert.equal(staleRoot.properties.has("--ink"), false);
applyPluginAppearance({ preference: "light", resolved: "light", tokens: BUILTIN_THEME_TOKENS.light }, staleRoot);
assert.equal(staleRoot.properties.get("--ink"), BUILTIN_THEME_TOKENS.light.ink);
assert.equal(hostHasFeature(["appearance@1"], "appearance@1"), true);
assert.equal(hostHasFeature([], "appearance@1"), false);
const applySource = await readFile(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");
assert.match(applySource, /__THEME_TOKEN_IDS__/);
assert.match(applySource, /plugin_appearance_apply_js/);
const applyJs = applySource
  .match(/const PLUGIN_APPEARANCE_APPLY_JS: &str = r##"([\s\S]*?)"##;/)[1]
  .replace("__THEME_TOKEN_IDS__", JSON.stringify(THEME_TOKEN_IDS));
const evalRoot = themeRoot();
vm.runInNewContext(`${applyJs}(appearance);`, {
  appearance: {
    preference: "dark",
    resolved: "dark",
    tokens: { ...BUILTIN_THEME_TOKENS.dark, "not-a-token": "#ffffff", ink: "#12345" },
  },
  document: { documentElement: evalRoot },
  window: { dispatchEvent() {} },
  CustomEvent: class {
    constructor() {}
  },
});
assert.equal(evalRoot.dataset.theme, "dark");
assert.equal(evalRoot.properties.get("--canvas"), BUILTIN_THEME_TOKENS.dark.canvas);
assert.equal(evalRoot.properties.has("--not-a-token"), false);
assert.equal(evalRoot.properties.has("--ink"), false);

const startupSource = await readFile(new URL("../static/theme-init.js", import.meta.url), "utf8");
const startupRoot = themeRoot();
vm.runInNewContext(startupSource, {
  document: { documentElement: startupRoot },
  localStorage: { getItem: () => "system" },
  matchMedia: () => ({ matches: true }),
});
assert.deepEqual(startupRoot.dataset, { theme: "dark", themePreference: "system" });
assert.equal(startupRoot.style.colorScheme, "dark");
assert.equal(startupRoot.properties.get("--ink"), BUILTIN_THEME_TOKENS.dark.ink);
assert.equal(startupRoot.properties.get("--rail-bg"), BUILTIN_THEME_TOKENS.dark["rail-bg"]);

cacheThemePackTokens({ light: BUILTIN_THEME_TOKENS.light, dark: BUILTIN_THEME_TOKENS.dark }, storage);
assert.equal(readCachedThemePackTokens(storage).light.accent, BUILTIN_THEME_TOKENS.light.accent);
const cachedPack = resolvedPackTokenCache(packs, { pluginId: "com.example.skins", themeId: "parchment" });
assert.equal(cachedPack.light.accent, "#aa7744");
assert.equal(resolvedPackTokenCache(packs, { pluginId: "com.example.skins", themeId: "missing" }), null);
cacheThemePackTokens(cachedPack, storage);
assert.equal(readCachedThemePackTokens(storage).light.accent, "#aa7744");
cacheThemePackTokens(null, storage);
assert.equal(readCachedThemePackTokens(storage), null);

const packStartupRoot = themeRoot();
vm.runInNewContext(startupSource, {
  document: { documentElement: packStartupRoot },
  localStorage: {
    getItem: (key) => {
      if (key === "daena-theme") return "light";
      if (key === "daena-theme-pack") {
        return JSON.stringify({
          light: { ...BUILTIN_THEME_TOKENS.light, accent: "#aa7744" },
          dark: BUILTIN_THEME_TOKENS.dark,
        });
      }
      return null;
    },
  },
  matchMedia: () => ({ matches: false }),
});
assert.equal(packStartupRoot.properties.get("--accent"), "#aa7744");

const corruptStartupRoot = themeRoot();
vm.runInNewContext(startupSource, {
  document: { documentElement: corruptStartupRoot },
  localStorage: {
    getItem: (key) => {
      if (key === "daena-theme") return "light";
      if (key === "daena-theme-pack") return JSON.stringify({ light: {}, dark: {} });
      return null;
    },
  },
  matchMedia: () => ({ matches: false }),
});
assert.equal(corruptStartupRoot.properties.get("--accent"), BUILTIN_THEME_TOKENS.light.accent);

function cssRule(source, selector) {
  const start = source.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `missing CSS rule ${selector}`);
  const end = source.indexOf("}", start);
  assert.notEqual(end, -1, `unterminated CSS rule ${selector}`);
  return source.slice(start, end + 1);
}

const sharedStyles = await readFile(new URL("../src/lib/shell/appearance.css", import.meta.url), "utf8");
assert.doesNotMatch(cssRule(sharedStyles, ":root"), /--ink:/);
assert.doesNotMatch(cssRule(sharedStyles, ':root[data-theme="dark"]'), /--ink:/);
assert.match(cssRule(sharedStyles, ":root"), /--theme-surface-bg: var\(--surface\)/);
assert.match(cssRule(sharedStyles, ':root[data-theme="dark"]'), /--shadow-sm:/);

const schemaSettingsSource = await readFile(new URL("../src/lib/SchemaSettingsPanel.svelte", import.meta.url), "utf8");
assert.match(cssRule(schemaSettingsSource, ".schema-plugin-toolbar"), /var\(--surface\)/);

const moduleSchemaSource = await readFile(new URL("../src/lib/ModuleSchemaPanel.svelte", import.meta.url), "utf8");
assert.match(cssRule(moduleSchemaSource, ".save-bar"), /var\(--surface\)/);

const gitSettingsSource = await readFile(new URL("../src/lib/GitSettingsPanel.svelte", import.meta.url), "utf8");
assert.match(cssRule(gitSettingsSource, ".git-diff-view"), /background: var\(--canvas\)/);
assert.match(cssRule(gitSettingsSource, ".git-diff-view span"), /width: max-content/);
assert.match(cssRule(gitSettingsSource, ".git-diff-view span"), /min-width: 100%/);
assert.match(cssRule(gitSettingsSource, ".git-diff-view.diff-wrap span"), /width: auto/);

console.log("theme tests passed");
