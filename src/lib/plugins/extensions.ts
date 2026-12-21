import type { PluginAdminEntry, PluginCatalogEntry, PluginPackageReview } from "../project/types";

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
  return `This project requires v${plugin.selectedVersion}. Install that version from a file or from Discover if available. Your project data is preserved.`;
}

export function installationGuidance(plugin: PluginAdminEntry, review: PluginPackageReview) {
  const missing = missingVersionNotice(plugin);
  if (missing) return missing;
  if (plugin.enabled) {
    const update = updateCandidate(plugin);
    return update
      ? `This project still uses v${plugin.selectedVersion}. Review v${update.version} in Updates.`
      : `This project uses v${plugin.selectedVersion ?? plugin.version}.`;
  }
  if (review.themes.length && !review.hasCode && !review.content.length) return "Choose the theme in Appearance.";
  return `Enable v${plugin.selectedVersion ?? plugin.version} from Installed to use it in this project.`;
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
