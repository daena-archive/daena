import { localizeUi } from "../i18n/ui.ts";
import type { InstalledPluginVersion, PluginAdminEntry, PluginCatalogEntry } from "../project/types";
import type { CatalogRefresh } from "./catalog-refresh.svelte";

type ExtensionRelease = Pick<InstalledPluginVersion, "id" | "version" | "publisher" | "digest">;
export type InstallProgress = "checking" | ExtensionRelease | null;
export interface ExtensionNotice {
  message: string;
  error?: boolean;
  installed?: ExtensionRelease;
}

export interface ExtensionActions {
  catalogRefresh: CatalogRefresh;
  rememberTrigger: (button: HTMLButtonElement) => void;
  installFromPicker: () => Promise<void>;
  retryAdmin: () => Promise<void>;
  refreshPluginRegistry: () => Promise<void>;
  installFromCatalog: (entry: PluginCatalogEntry) => Promise<void>;
  previewUpgrade: (plugin: PluginAdminEntry, version: string) => Promise<void>;
  confirmRollback: (plugin: PluginAdminEntry, version: string) => Promise<void>;
  confirmUninstall: (plugin: PluginAdminEntry, version: string) => Promise<void>;
  retryPlugin: (plugin: PluginAdminEntry) => Promise<void>;
  openDeleteData: (plugin: PluginAdminEntry) => Promise<void>;
  togglePluginEnabled: (plugin: PluginAdminEntry) => Promise<void>;
  reviewPluginCapabilities: (plugin: PluginAdminEntry) => Promise<void>;
}

// Local builds can share the catalog's ID and version. Only attach actions and
// release notes to the actual package, including when using a saved catalog.
export function matchesRelease(
  release: Pick<PluginCatalogEntry, keyof ExtensionRelease>,
  id: string,
  target: Omit<ExtensionRelease, "id"> | undefined,
) {
  return (
    release.id === id &&
    target !== undefined &&
    release.version === target.version &&
    release.publisher === target.publisher &&
    !!release.digest &&
    release.digest.toLowerCase() === target.digest?.toLowerCase()
  );
}

export function matchesExtension(plugin: PluginAdminEntry, query: string, state: string, origin: string) {
  const search = query.trim().toLowerCase();
  return (
    (!state || state === (plugin.enabled ? "enabled" : "disabled")) &&
    (!origin || origin === plugin.distribution.origin) &&
    [plugin.name, plugin.id, plugin.publisher].some((value) => value.toLowerCase().includes(search))
  );
}

function missingSelection(plugin: PluginAdminEntry) {
  const version = plugin.selectedVersion;
  return (
    version &&
    plugin.distribution.origin === "installed" &&
    !plugin.installedVersions.some((v) => v.version === version)
  );
}

export function missingVersionNotice(plugin: PluginAdminEntry) {
  if (!missingSelection(plugin)) return null;
  return localizeUi(
    "This project requires v{0}. Install that version from a file or from Discover if available. Your project data is preserved.",
    plugin.selectedVersion,
  );
}

// Match the package review's code and content checks, including mixed theme packages.
function themeOnly(plugin: PluginAdminEntry) {
  return (
    plugin.themes?.length &&
    !plugin.entrypoints.ui &&
    !plugin.entrypoints.wasm &&
    !plugin.schemas.length &&
    !plugin.templates.length &&
    !plugin.records?.length &&
    !plugin.views.length &&
    !plugin.commands.length &&
    !plugin.importers?.length
  );
}

export function installedReleaseState(plugin: PluginAdminEntry, version: string) {
  if (plugin.distribution.origin !== "installed" || !plugin.installedVersions.some((v) => v.version === version)) {
    return "unavailable";
  }
  if (missingSelection(plugin)) return "missing";
  if (updateCandidate(plugin)?.version === version) return "update";
  // enableModule takes an ID, so it can only enable the project's effective manifest.
  if ((plugin.selectedVersion ?? plugin.version) !== version) return "other-version";
  if (themeOnly(plugin)) return "theme";
  if (plugin.lifecycle.state === "quarantined") return "quarantined";
  if (!plugin.dependencyState.resolved) return "dependencies";
  return plugin.enabled ? "enabled" : "enable";
}

export function updateCandidate(plugin: PluginAdminEntry) {
  return plugin.enabled && plugin.selectedVersion && !missingSelection(plugin)
    ? plugin.installedVersions.find((v) => v.isActiveCandidate && !v.isSelected && !v.bundled)
    : undefined;
}

export function sortedCatalog(entries: PluginCatalogEntry[], sort: "name" | "downloads") {
  return [...entries].sort(
    (a, b) =>
      (sort === "downloads" ? (b.downloads ?? -1) - (a.downloads ?? -1) : 0) ||
      a.name.localeCompare(b.name) ||
      a.id.localeCompare(b.id),
  );
}

export function releaseLinks(artifact: string) {
  const match = /^https:\/\/github\.com\/([\w.-]+)\/([\w.-]+)\/releases\/download\/([^/?#]+)\/[^/?#]+$/.exec(artifact);
  if (!match || match.slice(1).some((part) => /^\.+$/.test(part) || part.includes("\\"))) return null;
  const source = `https://github.com/${match[1]}/${match[2]}`;
  return { source, release: `${source}/releases/tag/${match[3]}` };
}
