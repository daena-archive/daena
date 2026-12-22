import { fromStore } from "svelte/store";
import { messages } from "../i18n/index.ts";
import { localizeUi } from "../i18n/ui.ts";
import type { WorkspaceSection } from "$lib/modules/workspace";
import type { ShellTab, TabIcon } from "$lib/navigation/tabs";
import type { Entity } from "$lib/project/client";
import { workspaceSectionLabel } from "../modules/workspace-presentation.ts";

const activeMessages = fromStore(messages);

export type ShellBreadcrumb = {
  key: string;
  label: string;
  action?: "section" | "view";
};

export function breadcrumbViewLabel(options: {
  section: WorkspaceSection;
  view: string;
  tabLabel?: string | null;
}): string | null {
  const { section, view, tabLabel } = options;
  if (section === "lore") {
    if (view === "wiki") return localizeUi("Wiki");
    if (view === "graph") return localizeUi("Graph");
    return null;
  }
  if (section === "houses") return view === "tree" ? localizeUi("Tree") : null;
  if (section === "writing" || section === "timeline") {
    if (view === "timeline") return null;
    const label = view === "reference" ? localizeUi("Reference pages") : (tabLabel?.trim() ?? "");
    return label || null;
  }
  return null;
}

export function shellBreadcrumbs(options: {
  home?: boolean;
  homeLabel?: string;
  settingsLabel?: string | null;
  sectionLabel: string;
  viewLabel?: string | null;
  entityName?: string | null;
  pluginLabel?: string | null;
}): ShellBreadcrumb[] {
  if (options.home) return [{ key: "home", label: options.homeLabel ?? "Home" }];
  if (options.settingsLabel) return [{ key: "settings", label: options.settingsLabel }];
  const items: ShellBreadcrumb[] = [{ key: "section", label: options.sectionLabel, action: "section" }];
  if (options.pluginLabel) {
    items.push({ key: "plugin", label: options.pluginLabel });
    return items;
  }
  if (options.viewLabel) items.push({ key: "view", label: options.viewLabel, action: "view" });
  if (options.entityName) items.push({ key: "entity", label: options.entityName });
  return items;
}

export function tabTitleFromBreadcrumbs(crumbs: ShellBreadcrumb[]): { title: string; tooltip: string } {
  if (crumbs.length === 0) return { title: "", tooltip: "" };
  const first = crumbs[0];
  const last = crumbs[crumbs.length - 1];
  const title = last.action === "view" && crumbs.length >= 2 ? `${first.label} · ${last.label}` : last.label;
  return { title, tooltip: crumbs.map((crumb) => crumb.label).join(" / ") };
}

/** Tree keeps its root independently of the entry selected in Houses. Older snapshots
 * can carry the retained selection's title and icon, even for the tree landing page. */
export function houseTreeTabPresentation(
  source: { treeRootId: string | null } | { entityId: string | null },
  entities: readonly Entity[],
) {
  const rootId = "treeRootId" in source ? source.treeRootId : source.entityId;
  const house = rootId ? entities.find((entity) => entity.id === rootId) : null;
  const icon: TabIcon = house
    ? { kind: "entity", section: "houses", entityType: house.entity_type ?? "" }
    : { kind: "section", section: "houses" };
  const crumbs = shellBreadcrumbs({
    sectionLabel: workspaceSectionLabel("houses", activeMessages.current.sections),
    viewLabel: breadcrumbViewLabel({ section: "houses", view: "tree" }),
    entityName: house?.name,
  });
  return { ...tabTitleFromBreadcrumbs(crumbs), icon };
}

/** A saved section title may be in the previous display language. Keep author and plugin names intact. */
export function inactiveTabLabels(tab: ShellTab, title: string, tabLabel?: string) {
  const { location, icon } = tab;
  if (location.kind !== "workspace" && location.kind !== "plugin") return { title, tooltip: title };
  const crumbs = shellBreadcrumbs({
    sectionLabel: workspaceSectionLabel(location.section, activeMessages.current.sections),
    viewLabel:
      location.kind === "workspace"
        ? breadcrumbViewLabel({ section: location.section, view: location.view, tabLabel })
        : null,
    pluginLabel: icon.kind === "plugin" ? title : null,
    entityName: icon.kind === "entity" ? title : null,
  });
  const labels = tabTitleFromBreadcrumbs(crumbs);
  return icon.kind === "section" ? labels : { title, tooltip: labels.tooltip };
}
