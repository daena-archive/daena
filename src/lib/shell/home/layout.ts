import { CATALOG_ICON_IDS } from "../../../../packages/plugin-sdk/src/generated.ts";
import type { CatalogIconId } from "$lib/entity-icons/catalog";

export interface Destination {
  kind: "template" | "gallery" | "entry" | "workspace" | "action";
  key: string;
  label?: string;
  icon?: CatalogIconId;
}

export type HomeSection = {
  id: string;
  visible: boolean;
  title?: string;
  icon?: CatalogIconId;
} & (
  | { kind: "continue" | "recent" }
  | { kind: "templates" | "buttons"; items: Destination[] }
  | { kind: "note"; text: string }
);

export interface HomeLayout {
  version: 1;
  activity: boolean;
  sections: HomeSection[];
}

export function defaultHome(keys: string[]): HomeLayout {
  const items: Destination[] = keys.map((key) => ({ kind: "template", key }));
  items.push({ kind: "gallery", key: "all" });
  return {
    version: 1,
    activity: true,
    sections: [
      { id: "continue", kind: "continue", visible: true },
      { id: "start", kind: "templates", visible: true, items },
      { id: "recent", kind: "recent", visible: true },
    ],
  };
}

export function resetHome(layout: HomeLayout, keys: string[]) {
  const next = defaultHome(keys);
  for (const section of layout.sections) {
    if (section.kind === "note" && section.text.trim()) next.sections.push({ ...section, visible: false });
  }
  return next;
}

export function homeActivity<T>(layout: HomeLayout, recents: T[]) {
  const enabled = (kind: HomeSection["kind"]) =>
    layout.activity && layout.sections.some((section) => section.kind === kind && section.visible);
  const latest = enabled("continue") ? recents[0] : undefined;
  return { latest, edits: enabled("recent") ? recents.slice(latest ? 1 : 0, 6) : [] };
}

export function move<T>(items: T[], from: number, to: number) {
  if (to < 0 || to >= items.length || from < 0 || from >= items.length || from === to) return;
  items.splice(to, 0, ...items.splice(from, 1));
}

function validIcon(icon: CatalogIconId | undefined) {
  return icon === undefined || CATALOG_ICON_IDS.includes(icon);
}

function validItem(item: Destination, templates: boolean) {
  if (!item || !validIcon(item.icon) || (item.label !== undefined && typeof item.label !== "string")) return false;
  if (typeof item.key !== "string" || !item.key) return false;
  if (item.kind === "gallery") return item.key === "all";
  if (item.kind === "template") return true;
  return !templates && ["entry", "workspace", "action"].includes(item.kind);
}

function validLayout(layout: HomeLayout) {
  if (layout?.version !== 1 || typeof layout.activity !== "boolean" || !Array.isArray(layout.sections)) return false;
  const ids = new Set<string>();
  for (const section of layout.sections) {
    if (!section || typeof section.id !== "string" || !section.id || ids.has(section.id)) return false;
    ids.add(section.id);
    if (typeof section.visible !== "boolean" || !validIcon(section.icon)) return false;
    if (section.title !== undefined && typeof section.title !== "string") return false;
    if (section.id === "start" && section.kind !== "templates") return false;
    if (section.kind === "continue" || section.kind === "recent") {
      if (section.id !== section.kind) return false;
    } else if (section.id === "continue" || section.id === "recent") return false;
    else if (section.kind === "note") {
      if (typeof section.text !== "string") return false;
    } else if (section.kind === "templates" || section.kind === "buttons") {
      if (
        !Array.isArray(section.items) ||
        !section.items.every((item) => validItem(item, section.kind === "templates"))
      )
        return false;
    } else return false;
  }
  return ids.has("continue") && ids.has("recent") && ids.has("start");
}

// Match the shell's tab scope. Copies with the same project name and entry IDs stay independent.
export function homeKey(root: string) {
  return "daena:home:" + root;
}

export function readHome(root: string) {
  let raw: string | null | undefined;
  try {
    raw = localStorage.getItem(homeKey(root));
    if (raw === null) return { raw, layout: null };
    const layout: HomeLayout = JSON.parse(raw);
    if (validLayout(layout)) return { raw, layout };
  } catch {
    // Distinguish a blocked read from a malformed or newer preference.
  }
  return { raw, layout: null, issue: raw === undefined ? "storage" : "invalid" } as const;
}

export function saveHome(root: string, expected: string | null | undefined, layout: HomeLayout) {
  try {
    const key = homeKey(root);
    if (!root) return "storage";
    if (localStorage.getItem(key) !== (expected ?? null)) return "conflict";
    localStorage.setItem(key, JSON.stringify(layout));
  } catch {
    return "storage";
  }
  return null;
}
