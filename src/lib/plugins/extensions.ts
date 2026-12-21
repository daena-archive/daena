import type { PluginAdminEntry, PluginCatalogEntry } from "../project/types";

export interface ExtensionActions {
  rememberTrigger: (button: HTMLButtonElement) => void;
  installFromPicker: () => Promise<void>;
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

export function matchesExtension(plugin: PluginAdminEntry, query: string, state: string, origin: string) {
  const search = query.trim().toLowerCase();
  return (
    (!state || state === (plugin.enabled ? "enabled" : "disabled")) &&
    (!origin || origin === plugin.distribution.origin) &&
    [plugin.name, plugin.id, plugin.publisher].some((value) => value.toLowerCase().includes(search))
  );
}

export function updateCandidate(plugin: PluginAdminEntry) {
  return plugin.enabled && plugin.selectedVersion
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
