import type {
  CollectionQuery,
  ProjectSection,
  SettingsSection,
  TimelineView,
  WorkspaceSection,
  WritingView,
} from "$lib/modules/workspace";

export type WorkspaceLocationView = string;

export interface WorkspaceCollectionLocation {
  query: Omit<CollectionQuery, "section">;
  expandedGroups: string[];
  collapsedGroups?: string[];
  scrollTop: number;
}

export interface WorkspacePaneDimensions {
  collectionWidth: number;
  contentWidth: number;
  inspectorWidth: number;
  viewportWidth: number;
}

export type ShellLocation =
  | { kind: "home" }
  | { kind: "settings"; section: SettingsSection }
  | { kind: "project"; section: ProjectSection }
  | {
      kind: "workspace";
      section: WorkspaceSection;
      view: WorkspaceLocationView;
      entityId: string | null;
      writingView: WritingView;
      timelineView: TimelineView;
      collection: WorkspaceCollectionLocation;
      panes: WorkspacePaneDimensions;
      surfaceScrollTop: number;
      moduleState?: Record<string, unknown> | null;
    }
  | {
      kind: "plugin";
      key: string;
      section: WorkspaceSection;
      entityId: string | null;
      surfaceScrollTop: number;
      moduleState?: Record<string, unknown> | null;
    };

export interface ShellNavigationHistory {
  back: ShellLocation[];
  forward: ShellLocation[];
}

export interface ShellNavigationTransition {
  target: ShellLocation;
  history: ShellNavigationHistory;
}

export const SHELL_HISTORY_LIMIT = 40;

export function emptyShellNavigationHistory(): ShellNavigationHistory {
  return { back: [], forward: [] };
}

function stableStringify(value: unknown): string {
  if (value === null || value === undefined) return "null";
  if (typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map((entry) => stableStringify(entry)).join(",")}]`;
  const record = value as Record<string, unknown>;
  const keys = Object.keys(record).sort();
  return `{${keys.map((key) => `${JSON.stringify(key)}:${stableStringify(record[key])}`).join(",")}}`;
}

function moduleStateHistoryKey(state: Record<string, unknown> | null | undefined): string {
  if (!state) return "null";
  const { viewport: _viewport, ...rest } = state;
  return stableStringify(rest);
}

export function shellLocationKey(location: ShellLocation): string {
  if (location.kind === "home") return "home";
  if (location.kind === "settings") return `settings:${location.section}`;
  if (location.kind === "project") return `project:${location.section}`;
  if (location.kind === "plugin") {
    const state = location.moduleState ?? {};
    const expansions = Array.isArray(state.expansions) ? [...(state.expansions as string[])].sort() : [];
    const selectedPersonId = typeof state.selectedPersonId === "string" ? state.selectedPersonId : "";
    const selectedRelationshipId = typeof state.selectedRelationshipId === "string" ? state.selectedRelationshipId : "";
    return `plugin:${location.key}:${location.section}:${location.entityId ?? ""}:${stableStringify({
      expansions,
      selectedPersonId,
      selectedRelationshipId,
    })}:${Math.round(location.surfaceScrollTop)}`;
  }
  return `workspace:${JSON.stringify({
    section: location.section,
    view: location.view,
    entityId: location.entityId,
    // A restore only applies the collection choice for the destination workspace.
    writingView: location.section === "writing" ? location.writingView : undefined,
    timelineView: location.section === "timeline" ? location.timelineView : undefined,
    surfaceScrollTop: Math.round(location.surfaceScrollTop),
    collection: {
      ...location.collection,
      scrollTop: Math.round(location.collection.scrollTop),
    },
    moduleState: moduleStateHistoryKey(location.moduleState),
  })}`;
}

export function sameShellLocation(left: ShellLocation, right: ShellLocation): boolean {
  return shellLocationKey(left) === shellLocationKey(right);
}

export function recordShellLocation(history: ShellNavigationHistory, current: ShellLocation): ShellNavigationHistory {
  if (history.back.at(-1) && sameShellLocation(history.back.at(-1)!, current)) {
    return {
      back: [...history.back.slice(0, -1), current],
      forward: history.forward,
    };
  }
  return {
    back: [...history.back, current].slice(-SHELL_HISTORY_LIMIT),
    forward: [],
  };
}

export function shellHistoryBack(
  history: ShellNavigationHistory,
  current: ShellLocation,
): ShellNavigationTransition | null {
  const target = history.back.at(-1);
  if (!target) return null;
  return {
    target,
    history: {
      back: history.back.slice(0, -1),
      forward: [current, ...history.forward].slice(0, SHELL_HISTORY_LIMIT),
    },
  };
}

export function shellHistoryForward(
  history: ShellNavigationHistory,
  current: ShellLocation,
): ShellNavigationTransition | null {
  const target = history.forward[0];
  if (!target) return null;
  return {
    target,
    history: {
      back: [...history.back, current].slice(-SHELL_HISTORY_LIMIT),
      forward: history.forward.slice(1),
    },
  };
}
