import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "svelte/compiler";

const root = fileURLToPath(new URL("../", import.meta.url));
const copy = readCatalog("ui-ja.json");
const missing = new Map();
const sources = new Set();
const messages = [];
const attrs =
  /^(?:title|placeholder|alt|aria-label|aria-description|aria-roledescription|aria-valuetext|description|subtitle|hint|label|message|caption|tooltip|heading|emptyText|confirmText|cancelText|helpText|[\w]+(?:Label|Placeholder|Message|Description|Hint))$/;
const hasWords = (value) => /[a-zA-Z]{2}/.test(value);

function decodeSingleQuoted(literal) {
  return literal.slice(1, -1).replace(/\\(['\\nrt])/g, (_, ch) => {
    if (ch === "n") return "\n";
    if (ch === "r") return "\r";
    if (ch === "t") return "\t";
    return ch;
  });
}

function readBalancedArgs(src, openIndex) {
  let depth = 0;
  let quote = null;
  for (let i = openIndex; i < src.length; i++) {
    const ch = src[i];
    if (quote) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(") depth++;
    else if (ch === ")") {
      depth--;
      if (depth === 0) return src.slice(openIndex + 1, i);
    }
  }
  return "";
}

function firstArgStringLiterals(args) {
  const literals = [];
  let depth = 0;
  let quote = null;
  let firstArg = args;
  for (let i = 0; i < args.length; i++) {
    const ch = args[i];
    if (quote) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[" || ch === "{") depth++;
    else if (ch === ")" || ch === "]" || ch === "}") depth--;
    else if (ch === "," && depth === 0) {
      firstArg = args.slice(0, i);
      break;
    }
  }
  const trimmed = firstArg.trim();
  const singleLiteral = /^("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')$/.exec(trimmed);
  if (singleLiteral) {
    literals.push(singleLiteral[1][0] === '"' ? JSON.parse(singleLiteral[1]) : decodeSingleQuoted(singleLiteral[1]));
    return literals;
  }
  if (trimmed.includes("?") && trimmed.includes(":")) {
    for (const match of trimmed.matchAll(/[?:]\s*("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')/g)) {
      const token = match[1];
      literals.push(token[0] === '"' ? JSON.parse(token) : decodeSingleQuoted(token));
    }
  }
  return literals;
}

function readCatalog(file) {
  return JSON.parse(readFileSync(join(root, "src/lib/i18n", file), "utf8"));
}

const placeholders = (text) => (text.match(/\{\w+\}/g) ?? []).sort();
function validateCatalog(file, catalog) {
  assert.ok(catalog && typeof catalog === "object" && !Array.isArray(catalog), file);
  for (const [source, translation] of Object.entries(catalog)) {
    const label = file + " — " + source;
    assert.ok(source.trim(), label);
    assert.equal(typeof translation, "string", label);
    assert.ok(translation.trim(), label);
    assert.deepEqual(placeholders(translation), placeholders(source), label);
  }
}

function recordSource(file, source) {
  sources.add(source);
  if (!Object.hasOwn(copy, source) && !missing.has(source)) missing.set(source, file);
}

function checkMarkup(node, file) {
  if (!node || typeof node !== "object") return;
  // Inline code documents literal API and HTML names.
  if (node.type === "RegularElement" && node.name === "code") return;
  if (node.type === "Fragment") {
    for (const child of node.nodes) {
      if (child.type === "Text" && hasWords(child.data)) messages.push([file, child.data.trim()]);
      else checkMarkup(child, file);
    }
    return;
  }
  if (node.type === "Attribute") {
    if (attrs.test(node.name) && Array.isArray(node.value)) {
      const text = node.value
        .filter((part) => part.type === "Text")
        .map((part) => part.data)
        .join("");
      if (hasWords(text)) messages.push([file, node.name, text]);
    }
    return;
  }
  for (const [key, value] of Object.entries(node)) {
    if (["expression", "loc", "metadata", "name_loc", "test"].includes(key)) continue;
    if (Array.isArray(value)) value.forEach((child) => checkMarkup(child, file));
    else if (value && typeof value === "object") checkMarkup(value, file);
  }
}

function checkDirectory(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) checkDirectory(path);
    else if (/\.(?:ts|svelte)$/.test(path)) {
      const src = readFileSync(path, "utf8");
      const file = relative(root, path);
      if (path.endsWith(".svelte")) checkMarkup(parse(src, { modern: true }).fragment, file);
      const usesShortName = /\btranslatePluginText\s+as\s+t\b/.test(src);
      for (const match of src.matchAll(
        /(?:\$ui|localizeUi|\$pluginText|translatePluginText|formatText|\btranslate|\bt)\(/g,
      )) {
        if (match[0] === "t(" && !usesShortName) continue;
        const args = readBalancedArgs(src, match.index + match[0].length - 1);
        for (const source of firstArgStringLiterals(args)) recordSource(file, source);
      }
    }
  }
}

checkDirectory(join(root, "src"));
checkDirectory(join(root, "packages/modules"));
// Manifest-provided UI text reaches the screen through computed keys.
for (const dir of readdirSync(join(root, "packages/modules"), { withFileTypes: true }).filter((entry) =>
  entry.isDirectory(),
)) {
  const files = readdirSync(join(root, "packages/modules", dir.name));
  if (!files.includes("manifest.json")) continue;
  const manifest = JSON.parse(readFileSync(join(root, "packages/modules", dir.name, "manifest.json"), "utf8"));
  const labels = [manifest.name, ...manifest.commands.map((command) => command.title)];
  for (const view of manifest.views ?? []) {
    labels.push(view.title);
    for (const component of view.components ?? []) {
      labels.push(component.label, component.title, component.placeholder, component.description, component.emptyText);
    }
  }
  for (const template of manifest.templates ?? []) labels.push(template.name, template.description);
  for (const theme of manifest.themes ?? []) labels.push(theme.name);
  for (const importer of manifest.importers ?? []) labels.push(importer.name, importer.description);
  for (const schema of manifest.schemas ?? []) {
    for (const type of schema.entityTypes) labels.push(type.name);
    for (const field of schema.fields) {
      labels.push(field.timeline?.label, field.timeline?.group);
      for (const item of [field, ...(field.metadataFields ?? [])]) {
        labels.push(item.label, ...(item.options ?? []));
        for (const variant of item.oneOf ?? []) labels.push(variant.label, ...(variant.options ?? []));
      }
    }
  }
  for (const label of labels.filter(Boolean)) recordSource(manifest.id, label);
}
// English markup is valid product copy. Give translators a list of places to add lookups.
for (const [file, ...parts] of messages) console.warn("Inline English:", file, ...parts);
validateCatalog("ui-ja.json", copy);
for (const file of ["menu-ja.json", "profile-ja.json", "native-errors.ja.json"]) {
  validateCatalog(file, readCatalog(file));
}

console.log("Japanese UI coverage: %d/%d detected messages", sources.size - missing.size, sources.size);
for (const [source, file] of missing) console.warn("Using English fallback:", file, JSON.stringify(source));
console.log("Application UI copy and interpolation checks passed");
