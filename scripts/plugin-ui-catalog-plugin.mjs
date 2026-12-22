import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, normalize, relative, resolve, sep } from "node:path";

const root = resolve(import.meta.dirname, "..");
const catalogPath = resolve(root, "src/lib/i18n/ui-ja.json");
const TRANSLATION_USAGE = /(?:\$ui|localizeUi|\$pluginText|translatePluginText|formatText|uiMessage)\b/;

function collectSourceFiles(target, out) {
  if (!existsSync(target)) return;
  const st = statSync(target);
  if (st.isFile()) {
    if (/\.(?:ts|js|svelte)$/.test(target)) out.push(target);
    return;
  }
  if (!st.isDirectory()) return;
  for (const entry of readdirSync(target, { withFileTypes: true })) {
    if (entry.name === "node_modules" || entry.name === "dist") continue;
    collectSourceFiles(join(target, entry.name), out);
  }
}

function decodeSingleQuoted(literal) {
  return literal.slice(1, -1).replace(/\\(['\\nrt])/g, (_, ch) => {
    if (ch === "n") return "\n";
    if (ch === "r") return "\r";
    if (ch === "t") return "\t";
    return ch;
  });
}

function collectStringLiterals(src, fullCatalog, selected) {
  for (const match of src.matchAll(/"(?:\\.|[^"\\])*"/g)) {
    try {
      const value = JSON.parse(match[0]);
      if (typeof value === "string" && Object.hasOwn(fullCatalog, value)) {
        selected.add(value);
      }
    } catch {
      // Ignore non-JSON string literals such as multiline escapes.
    }
  }
  for (const match of src.matchAll(/'(?:\\.|[^'\\])*'/g)) {
    const value = decodeSingleQuoted(match[0]);
    if (Object.hasOwn(fullCatalog, value)) {
      selected.add(value);
    }
  }
}

function collectManifestLabels(manifestDir, out) {
  const manifestPath = join(manifestDir, "manifest.json");
  if (!existsSync(manifestPath)) return;
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  out.push(manifest.name);
  for (const command of manifest.commands ?? []) out.push(command.title);
  for (const view of manifest.views ?? []) {
    out.push(view.title);
    for (const component of view.components ?? []) {
      out.push(component.label, component.title, component.placeholder, component.description, component.emptyText);
    }
  }
  for (const template of manifest.templates ?? []) out.push(template.name, template.description);
  for (const theme of manifest.themes ?? []) out.push(theme.name);
  for (const importer of manifest.importers ?? []) out.push(importer.name, importer.description);
  for (const schema of manifest.schemas ?? []) {
    for (const type of schema.entityTypes ?? []) out.push(type.name);
    for (const field of schema.fields ?? []) {
      out.push(field.timeline?.label, field.timeline?.group);
      for (const item of [field, ...(field.metadataFields ?? [])]) {
        out.push(item.label, ...(item.options ?? []));
        for (const variant of item.oneOf ?? []) out.push(variant.label, ...(variant.options ?? []));
      }
    }
  }
}

function isInsideRoot(filePath, resolvedRoots) {
  const clean = normalize(filePath);
  return resolvedRoots.some((dir) => clean === dir || clean.startsWith(dir + sep));
}

export function allModuleManifestDirs() {
  const base = resolve(root, "packages/modules");
  return readdirSync(base, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(base, entry.name, "manifest.json")))
    .map((entry) => join("packages/modules", entry.name));
}

export function pluginUiCatalogPlugin({ roots = [], manifestDirs = [], includePrefixes = [], extraKeys = [] } = {}) {
  const resolvedRoots = roots.map((entry) => resolve(root, entry));
  const resolvedManifestDirs = manifestDirs.map((entry) => resolve(root, entry));
  const virtualId = "\0daena:plugin-ui-ja";

  function buildSubset() {
    const fullCatalog = JSON.parse(readFileSync(catalogPath, "utf8"));
    const selected = new Set();
    const files = [];
    for (const dir of resolvedRoots) collectSourceFiles(dir, files);
    for (const file of files) {
      collectStringLiterals(readFileSync(file, "utf8"), fullCatalog, selected);
    }
    const manifestLabels = [];
    for (const dir of resolvedManifestDirs) collectManifestLabels(dir, manifestLabels);
    for (const label of manifestLabels) {
      if (typeof label === "string" && Object.hasOwn(fullCatalog, label)) {
        selected.add(label);
      }
    }
    if (includePrefixes.length > 0) {
      for (const key of Object.keys(fullCatalog)) {
        if (includePrefixes.some((prefix) => key.startsWith(prefix))) {
          selected.add(key);
        }
      }
    }
    for (const key of extraKeys) {
      if (Object.hasOwn(fullCatalog, key)) selected.add(key);
    }
    const subset = {};
    for (const key of [...selected].sort()) {
      subset[key] = fullCatalog[key];
    }
    return `export default ${JSON.stringify(subset)};`;
  }

  return {
    name: "daena-plugin-ui-catalog",
    enforce: "pre",
    resolveId(source, importer) {
      if (source === catalogPath) return virtualId;
      if (!source.endsWith("ui-ja.json")) return null;
      if (!importer) return null;
      const candidate = resolve(resolve(importer, ".."), source);
      if (normalize(candidate) === normalize(catalogPath)) return virtualId;
      return null;
    },
    load(id) {
      if (id === virtualId) return buildSubset();
      return null;
    },
    buildEnd() {
      // An omitted translation root only affects translated views. English remains usable.
      if (!process.env.DAENA_CHECK_TRANSLATIONS) return;
      const unexpected = new Set();
      for (const rawId of this.getModuleIds()) {
        if (rawId.startsWith("\0")) continue;
        const cleanId = rawId.split("?", 1)[0];
        if (!cleanId.startsWith(root + sep)) continue;
        if (cleanId.includes(`${sep}node_modules${sep}`)) continue;
        if (normalize(cleanId) === normalize(catalogPath)) continue;
        if (isInsideRoot(cleanId, resolvedRoots)) continue;
        if (!existsSync(cleanId)) continue;
        const src = readFileSync(cleanId, "utf8");
        if (TRANSLATION_USAGE.test(src)) {
          unexpected.add(relative(root, cleanId));
        }
      }
      if (unexpected.size > 0) {
        this.error(
          `pluginUiCatalogPlugin omitted translated files outside configured roots: ${[...unexpected].sort().join(", ")}`,
        );
      }
    },
  };
}
