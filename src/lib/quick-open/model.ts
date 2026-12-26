import type { EntityTypeColor, IconRef } from "$lib/project/client";
import { localizeUi } from "../i18n/ui.ts";
import { workspaceSectionDescription, type WorkspaceSection } from "../modules/workspace.ts";

export type QuickOpenCategory = "Results" | "Recent" | "Destinations" | "Create" | "Commands";

export type QuickOpenAction =
  | { kind: "entity"; entityId: string }
  | { kind: "map-feature"; mapEntityId: string; featureId: string }
  | { kind: "destination"; destination: string }
  | { kind: "create"; templateKey: string }
  | { kind: "command"; command: "template-gallery" | "archive" | "snapshots" | "settings" | "plugins" };

export interface QuickOpenItem {
  id: string;
  category: QuickOpenCategory;
  label: string;
  description: string;
  keywords?: string[];
  icon?: IconRef;
  iconColor?: EntityTypeColor;
  pluginId?: string | null;
  action: QuickOpenAction;
}

const categoryOrder: QuickOpenCategory[] = ["Results", "Recent", "Destinations", "Create", "Commands"];

function destinationDescription(section: WorkspaceSection) {
  switch (section) {
    case "lore":
      return localizeUi("People, places and factions");
    case "houses":
      return localizeUi("Family trees and lineages");
    case "timeline":
      return localizeUi("Events, eras and calendars");
    case "writing":
      return localizeUi("Manuscripts and reference pages");
    case "language":
      return localizeUi("Writing systems, grammar and vocabulary");
    case "maps":
      return localizeUi("Canvases and physical worlds");
  }
}

// Keep the former localized descriptions searchable even after shortening the rows.
export function quickOpenDestination(section: WorkspaceSection | "home") {
  if (section === "home") {
    return {
      description: localizeUi("Recent entries and workspaces"),
      keywords: ["home", "overview", localizeUi("Overview, workspaces, and recent activity")],
    };
  }
  return {
    description: destinationDescription(section),
    keywords: [section, "workspace", localizeUi("{0} workspace", workspaceSectionDescription(section))],
  };
}

export function quickOpenCreation(moduleLabel: string, keywords: string[]) {
  return {
    description: moduleLabel,
    keywords: [...keywords, "open focused creation", localizeUi("{0} · open focused creation", moduleLabel)],
  };
}

function normalized(value: string) {
  return value.trim().toLocaleLowerCase();
}

function itemScore(item: QuickOpenItem, query: string) {
  if (!query) return 1;
  const label = normalized(item.label);
  const description = normalized(item.description);
  const keywords = normalized(item.keywords?.join(" ") ?? "");
  if (label === query) return 100;
  if (label.startsWith(query)) return 80;
  if (label.includes(query)) return 60;
  if (keywords.includes(query)) return 40;
  if (description.includes(query)) return 20;
  const terms = query.split(/\s+/).filter(Boolean);
  const haystack = `${label} ${description} ${keywords}`;
  return terms.every((term) => haystack.includes(term)) ? 10 : 0;
}

export function rankQuickOpenItems(items: QuickOpenItem[], query: string, limit = 40) {
  const needle = normalized(query);
  return items
    .map((item, index) => ({ item, index, score: itemScore(item, needle) }))
    .filter(({ score }) => score > 0)
    .sort(
      (left, right) =>
        right.score - left.score ||
        categoryOrder.indexOf(left.item.category) - categoryOrder.indexOf(right.item.category) ||
        left.index - right.index,
    )
    .slice(0, limit)
    .map(({ item }) => item);
}

export function moveQuickOpenIndex(current: number, direction: number, itemCount: number) {
  if (itemCount <= 0) return -1;
  const normalizedCurrent = current < 0 || current >= itemCount ? 0 : current;
  return (normalizedCurrent + direction + itemCount) % itemCount;
}

export function groupQuickOpenItems(items: QuickOpenItem[]) {
  return categoryOrder
    .map((category) => ({ category, items: items.filter((item) => item.category === category) }))
    .filter((group) => group.items.length > 0);
}
