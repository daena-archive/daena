import type { WorkspaceSection } from "$lib/modules/workspace";
import type { ShellLocation, ShellNavigationHistory } from "./history.ts";
import { SHELL_HISTORY_LIMIT, emptyShellNavigationHistory } from "./history.ts";

export type TabIcon =
  | { kind: "home" }
  | { kind: "settings" }
  | { kind: "project" }
  | { kind: "section"; section: WorkspaceSection }
  | { kind: "entity"; section: WorkspaceSection; entityType: string }
  | { kind: "plugin"; key: string };

export interface ShellTab {
  id: string;
  location: ShellLocation;
  history: ShellNavigationHistory;
  pinned: boolean;
  title: string; // last known title, shown before restore
  icon: TabIcon;
  lastActiveAt: number; // ms timestamp supplied by caller
}

export interface ShellTabGroup {
  id: string;
  tabs: ShellTab[];
  activeTabId: string;
}

export interface ShellTabsState {
  version: typeof TABS_STATE_VERSION;
  groups: ShellTabGroup[]; // left to right
  splitRatio: number;
  activeGroupId: string;
  closed: ShellTab[]; // most recently closed LAST, at most CLOSED_TAB_LIMIT
}

export interface NewTab {
  id: string;
  location: ShellLocation;
  title: string;
  icon: TabIcon;
  history?: ShellNavigationHistory; // default emptyShellNavigationHistory()
  pinned?: boolean; // default false
}

export const TABS_STATE_VERSION = 2;
const DEFAULT_SPLIT_RATIO = 0.5;
export const CLOSED_TAB_LIMIT = 10;
export const TAB_GROUP_LIMIT = 100;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

export function createTabsState(first: NewTab, groupId: string, now: number): ShellTabsState {
  const tab = buildTab(first, now);
  return {
    version: TABS_STATE_VERSION,
    groups: [{ id: groupId, tabs: [tab], activeTabId: tab.id }],
    activeGroupId: groupId,
    splitRatio: DEFAULT_SPLIT_RATIO,
    closed: [],
  };
}

export function activeGroup(state: ShellTabsState): ShellTabGroup {
  const group = state.groups.find((candidate) => candidate.id === state.activeGroupId);
  if (!group) throw new Error(`Active tab group "${state.activeGroupId}" is missing`);
  return group;
}

export function activeTab(state: ShellTabsState): ShellTab {
  return groupActiveTab(activeGroup(state));
}

export function groupActiveTab(group: ShellTabGroup): ShellTab {
  const tab = group.tabs.find((candidate) => candidate.id === group.activeTabId);
  if (!tab) throw new Error(`Active tab "${group.activeTabId}" is missing from group "${group.id}"`);
  return tab;
}

export function findTab(
  state: ShellTabsState,
  tabId: string,
): { group: ShellTabGroup; tab: ShellTab; index: number } | null {
  for (const group of state.groups) {
    const index = group.tabs.findIndex((candidate) => candidate.id === tabId);
    if (index !== -1) return { group, tab: group.tabs[index], index };
  }
  return null;
}

// New-tab requests can identify a destination before any editor is loaded.
type TabDestination =
  | { kind: "home" | "settings" | "project" }
  | { kind: "plugin"; key: string; entityId: string | null }
  | { kind: "workspace"; section: WorkspaceSection; view: string; entityId: string | null };

export function tabIdentity(location: TabDestination): string {
  switch (location.kind) {
    case "home":
      return "home";
    case "settings":
      return "settings";
    case "project":
      return "project";
    case "plugin":
      return `plugin:${location.key}:${location.entityId ?? ""}`;
    case "workspace":
      return `workspace:${location.section}:${location.view}:${location.entityId ?? ""}`;
  }
}

/** Entry ownership crosses workspace views and plugin keys. Inactive tabs never hold an entry. */
export function liveEntryId(location: ShellLocation): string | null {
  return location.kind === "workspace" || location.kind === "plugin" ? location.entityId : null;
}

export function sameLiveEntry(left: ShellLocation, right: ShellLocation): boolean {
  const id = liveEntryId(left);
  return id !== null && id === liveEntryId(right);
}

/** Preflight a navigation or history target before leaving the current editor. */
export function conflictingEntryGroup(
  state: ShellTabsState,
  groupId: string,
  target: ShellLocation,
): ShellTabGroup | undefined {
  return state.groups.find((group) => group.id !== groupId && sameLiveEntry(groupActiveTab(group).location, target));
}

export function findTabByIdentity(state: ShellTabsState, identity: string): ShellTab | null {
  let best: ShellTab | null = null;
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      if (tabIdentity(tab.location) !== identity) continue;
      if (!best || tab.lastActiveAt > best.lastActiveAt) best = tab;
    }
  }
  return best;
}

export function mostRecentTabForSection(state: ShellTabsState, section: WorkspaceSection): ShellTab | null {
  let best: ShellTab | null = null;
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      const location = tab.location;
      if (location.kind !== "workspace" && location.kind !== "plugin") continue;
      if (location.section !== section) continue;
      if (!best || tab.lastActiveAt > best.lastActiveAt) best = tab;
    }
  }
  return best;
}

// ---------------------------------------------------------------------------
// Mutations. Each returns a new state, or the same object when nothing changes.
// ---------------------------------------------------------------------------

export function focusGroup(state: ShellTabsState, groupId: string, now?: number): ShellTabsState {
  const group = state.groups.find((candidate) => candidate.id === groupId);
  if (!group || group.id === state.activeGroupId) return state;
  // Snapshot updates and discards have no clock. Keep the existing timestamps in those paths.
  if (now === undefined) return { ...state, activeGroupId: group.id };
  return activateInGroup(state, group, group.activeTabId, now);
}

export function setSplitRatio(state: ShellTabsState, ratio: number): ShellTabsState {
  if (!validSplitRatio(ratio) || ratio === state.splitRatio) return state;
  return { ...state, splitRatio: ratio };
}

export function moveTabToGroup(
  state: ShellTabsState,
  tabId: string,
  targetGroupId: string,
  now: number,
): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const { group, tab } = found;
  const source = withoutTab(group, found.index);
  let target: ShellTabGroup;
  if (targetGroupId === "new-right") {
    if (state.groups.length !== 1 || !source) return state;
    target = { id: group.id === "right" ? "left" : "right", activeTabId: tabId, tabs: [] };
  } else {
    const existing = state.groups.find((candidate) => candidate.id === targetGroupId);
    if (!existing || existing.id === group.id || existing.tabs.length >= TAB_GROUP_LIMIT) return state;
    target = existing;
  }

  // Check the final pair together. Removing first could transiently conflict with the
  // destination's outgoing tab, or uncover a second view of the moving entry.
  if (source && sameLiveEntry(groupActiveTab(source).location, tab.location)) {
    return focusGroup(state, group.id, now);
  }

  const moved = { ...tab, lastActiveAt: now };
  const destination = { ...target, activeTabId: tabId, tabs: partitionPinned([...target.tabs, moved]) };
  const groups = source ? [source, destination] : [destination];
  if (state.groups[0].id === destination.id) groups.reverse();
  return { ...state, groups, activeGroupId: destination.id };
}

export function openTab(
  state: ShellTabsState,
  tab: NewTab,
  now: number,
  options?: { activate?: boolean; position?: "after-active" | "end" },
): ShellTabsState {
  if (findTab(state, tab.id)) return state;
  const activate = options?.activate ?? true;
  const position = options?.position ?? "after-active";
  const group = activeGroup(state);
  const owner = activate && conflictingEntryGroup(state, group.id, tab.location);
  if (owner) return focusGroup(state, owner.id, now);
  if (group.tabs.length >= TAB_GROUP_LIMIT) return state;
  const activeIndex = group.tabs.findIndex((candidate) => candidate.id === group.activeTabId);
  const pinnedCount = countPinned(group.tabs);
  const pinned = tab.pinned ?? false;
  let insertAt: number;
  if (pinned) {
    insertAt = pinnedCount;
  } else if (position === "end") {
    insertAt = group.tabs.length;
  } else if (group.tabs[activeIndex].pinned) {
    insertAt = pinnedCount;
  } else {
    insertAt = activeIndex + 1;
  }
  const created = buildTab(tab, activate ? now : 0);
  const tabs = [...group.tabs.slice(0, insertAt), created, ...group.tabs.slice(insertAt)];
  return replaceGroup(state, {
    ...group,
    tabs,
    activeTabId: activate ? created.id : group.activeTabId,
  });
}

/** Create the destination directly so splitting never needs a spare slot in the source. */
export function openTabToSide(state: ShellTabsState, tab: NewTab, now: number): ShellTabsState {
  if (findTab(state, tab.id)) return state;
  const peer = state.groups.find((group) => group.id !== state.activeGroupId);
  if (peer) {
    const focused = focusGroup(state, peer.id);
    const next = openTab(focused, tab, now);
    return next === focused ? state : next;
  }
  if (sameLiveEntry(activeTab(state).location, tab.location)) return state;
  const id = state.activeGroupId === "right" ? "left" : "right";
  const group = { id, activeTabId: tab.id, tabs: [buildTab(tab, now)] };
  return { ...state, groups: [...state.groups, group], activeGroupId: id };
}

export function canDuplicateTab(location: ShellLocation, tabCount: number): boolean {
  return tabCount < TAB_GROUP_LIMIT && location.kind !== "settings" && location.kind !== "project";
}

/** Duplicate the menu target, which need not be the group's active tab. */
export function duplicateTab(state: ShellTabsState, sourceId: string, id: string, now: number): ShellTabsState {
  const source = findTab(state, sourceId);
  if (!source || !canDuplicateTab(source.tab.location, source.group.tabs.length) || findTab(state, id)) return state;
  const { group, tab, index } = source;
  const owner = conflictingEntryGroup(state, group.id, tab.location);
  if (owner) return focusGroup(state, owner.id, now);

  // Tabs are JSON snapshots. Detach nested module state and both history
  // stacks too, including when the source is a Svelte state proxy.
  const copy: ShellTab = JSON.parse(JSON.stringify(tab));
  const tabs = [...group.tabs];
  const insertAt = tab.pinned ? countPinned(tabs) : index + 1;
  tabs.splice(insertAt, 0, { ...copy, id, pinned: false, lastActiveAt: now });
  return { ...replaceGroup(state, { ...group, tabs, activeTabId: id }), activeGroupId: group.id };
}

export function activateTab(state: ShellTabsState, tabId: string, now: number): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const owner = conflictingEntryGroup(state, found.group.id, found.tab.location);
  if (owner) return focusGroup(state, owner.id, now);
  return activateInGroup(state, found.group, tabId, now);
}

function activateInGroup(state: ShellTabsState, group: ShellTabGroup, tabId: string, now: number): ShellTabsState {
  const tabs = group.tabs.map((tab) => (tab.id === tabId ? { ...tab, lastActiveAt: now } : tab));
  return {
    ...replaceGroup(state, { ...group, tabs, activeTabId: tabId }),
    activeGroupId: group.id,
  };
}

export function updateTab(
  state: ShellTabsState,
  tabId: string,
  patch: Partial<Pick<ShellTab, "location" | "history" | "title" | "icon">>,
): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  if (patch.location && found.group.activeTabId === tabId) {
    const owner = conflictingEntryGroup(state, found.group.id, patch.location);
    if (owner) return focusGroup(state, owner.id);
  }
  const next: ShellTab = { ...found.tab };
  if (patch.location !== undefined) next.location = patch.location;
  if (patch.history !== undefined) next.history = copyHistory(patch.history);
  if (patch.title !== undefined) next.title = patch.title;
  if (patch.icon !== undefined) next.icon = patch.icon;
  const tabs = found.group.tabs.map((tab) => (tab.id === tabId ? next : tab));
  return replaceGroup(state, { ...found.group, tabs });
}

/** Removes a tab without pushing it onto `closed`. The last tab is kept. */
export function discardTab(state: ShellTabsState, tabId: string): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found || totalTabCount(state) === 1) return state;

  return removeTab(state, found.group, found.index);
}

/**
 * Drops open and closed tabs `keep` rejects. Dropped open tabs are not pushed
 * onto `closed`. An emptied active group activates its neighbour, as `closeTab`
 * does. Nothing left becomes one group holding `replacement`.
 */
export function pruneTabs(
  state: ShellTabsState,
  keep: (tab: ShellTab) => boolean,
  replacement: NewTab,
  now: number,
): ShellTabsState {
  let dropped = false;
  const closed = state.closed.filter((tab) => {
    if (keep(tab)) return true;
    dropped = true;
    return false;
  });

  const groups: ShellTabGroup[] = [];
  for (const group of state.groups) {
    const tabs = group.tabs.filter((tab) => {
      if (keep(tab)) return true;
      dropped = true;
      return false;
    });
    if (tabs.length === 0) continue;

    const kept = new Set(tabs);
    const activeTabId = tabs.some((tab) => tab.id === group.activeTabId)
      ? group.activeTabId
      : (keptNeighbour(group.tabs, group.activeTabId, (tab) => kept.has(tab)) ?? tabs[0]).id;
    groups.push({ ...group, tabs, activeTabId });
  }

  if (!dropped) return state;
  if (groups.length === 0) {
    const tab = buildTab(replacement, now);
    return {
      ...state,
      groups: [{ id: state.activeGroupId, tabs: [tab], activeTabId: tab.id }],
      activeGroupId: state.activeGroupId,
      closed,
    };
  }

  return finishRemoval(state, groups, closed, now);
}

export function closeTab(state: ShellTabsState, tabId: string, now: number, replacement: NewTab): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const closed = pushClosed(state.closed, [found.tab]);

  if (totalTabCount(state) === 1) {
    const tab = buildTab(replacement, now);
    return {
      ...state,
      groups: [{ id: found.group.id, tabs: [tab], activeTabId: tab.id }],
      activeGroupId: found.group.id,
      closed,
    };
  }

  return removeTab({ ...state, closed }, found.group, found.index, now);
}

/** Close inactive copies first so none can become the replacement editor. */
export function closeTabsForEntity(state: ShellTabsState, entityId: string, now: number, replacement: NewTab) {
  let next = state;
  let activeId: string | undefined;
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      if (liveEntryId(tab.location) !== entityId) continue;
      if (tab.id === group.activeTabId) activeId = tab.id;
      else next = closeTab(next, tab.id, now, replacement);
    }
  }
  return activeId ? closeTab(next, activeId, now, replacement) : next;
}

export function closeOtherTabs(state: ShellTabsState, tabId: string, now: number): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const { group } = found;
  const owner = conflictingEntryGroup(state, group.id, found.tab.location);
  if (owner) return focusGroup(state, owner.id, now);
  const closing = group.tabs.filter((tab) => !tab.pinned && tab.id !== tabId);
  const tabs = group.tabs
    .filter((tab) => tab.pinned || tab.id === tabId)
    .map((tab) => (tab.id === tabId ? { ...tab, lastActiveAt: now } : tab));
  return {
    ...replaceGroup(state, { ...group, tabs, activeTabId: tabId }),
    activeGroupId: group.id,
    closed: pushClosed(state.closed, closing),
  };
}

export function closeTabsToRight(state: ShellTabsState, tabId: string, now: number): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const { group, index } = found;
  const closing = group.tabs.filter((tab, position) => position > index && !tab.pinned);
  if (closing.length === 0) return state;

  const tabs = group.tabs.filter((tab, position) => position <= index || tab.pinned);
  const closesActive = closing.some((tab) => tab.id === group.activeTabId);
  const next = replaceGroup(state, { ...group, tabs, activeTabId: closesActive ? tabId : group.activeTabId });
  return finishRemoval(state, next.groups, pushClosed(state.closed, closing), now);
}

/**
 * Closes every unpinned tab of the group that holds `tabId`, keeping pinned
 * tabs. Closed tabs are pushed left to right.
 */
export function closeAllTabs(state: ShellTabsState, tabId: string, now: number, replacement: NewTab): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found) return state;
  const { group } = found;
  const closing = group.tabs.filter((tab) => !tab.pinned);
  if (closing.length === 0) return state;
  const closed = pushClosed(state.closed, closing);

  const pinned = group.tabs.filter((tab) => tab.pinned);
  if (pinned.length > 0) {
    const activeKept = pinned.some((tab) => tab.id === group.activeTabId);
    const activeTabId = activeKept ? group.activeTabId : pinned[0].id;
    const next = replaceGroup(state, { ...group, tabs: pinned, activeTabId });
    return finishRemoval(state, next.groups, closed, now);
  }

  if (totalTabCount(state) === group.tabs.length) {
    const tab = buildTab(replacement, now);
    return {
      ...state,
      groups: [{ id: group.id, tabs: [tab], activeTabId: tab.id }],
      activeGroupId: group.id,
      closed,
    };
  }

  return finishRemoval(
    state,
    state.groups.filter((candidate) => candidate.id !== group.id),
    closed,
    now,
  );
}

export function canReopenClosedTab(state: ShellTabsState, group: ShellTabGroup): boolean {
  const entry = state.closed.at(-1);
  return (
    !!entry &&
    (group.tabs.length < TAB_GROUP_LIMIT ||
      !!conflictingEntryGroup(state, group.id, entry.location) ||
      !!findTabByIdentity(state, tabIdentity(entry.location)))
  );
}

export function reopenClosedTab(state: ShellTabsState, now: number): ShellTabsState {
  const entry = state.closed.at(-1);
  if (!entry) return state;
  const withoutEntry: ShellTabsState = { ...state, closed: state.closed.slice(0, -1) };

  const owner = conflictingEntryGroup(state, state.activeGroupId, entry.location);
  if (owner) return focusGroup(withoutEntry, owner.id, now);
  const existing = findTabByIdentity(state, tabIdentity(entry.location));
  if (existing) return activateTab(withoutEntry, existing.id, now);
  if (findTab(state, entry.id)) return withoutEntry;
  if (activeGroup(state).tabs.length >= TAB_GROUP_LIMIT) return state;

  return openTab(
    withoutEntry,
    {
      id: entry.id,
      location: entry.location,
      title: entry.title,
      icon: entry.icon,
      history: entry.history,
      pinned: entry.pinned,
    },
    now,
  );
}

export function setTabPinned(state: ShellTabsState, tabId: string, pinned: boolean): ShellTabsState {
  const found = findTab(state, tabId);
  const next = Boolean(pinned);
  if (!found || found.tab.pinned === next) return state;
  const { group } = found;
  const remaining = group.tabs.filter((tab) => tab.id !== tabId);
  // Pinning goes to the end of the pinned region; unpinning to the start of the
  // unpinned region. Both are the count of pinned tabs left in the group.
  const insertAt = countPinned(remaining);
  const moved: ShellTab = { ...found.tab, pinned: next };
  const tabs = [...remaining.slice(0, insertAt), moved, ...remaining.slice(insertAt)];
  return replaceGroup(state, { ...group, tabs });
}

export function moveTab(state: ShellTabsState, tabId: string, toIndex: number): ShellTabsState {
  const found = findTab(state, tabId);
  if (!found || !Number.isFinite(toIndex)) return state;
  const { group, index, tab } = found;
  const pinnedCount = countPinned(group.tabs);
  const min = tab.pinned ? 0 : pinnedCount;
  const max = tab.pinned ? pinnedCount - 1 : group.tabs.length - 1;
  const target = Math.min(Math.max(Math.trunc(toIndex), min), max);
  if (target === index) return state;
  const tabs = group.tabs.filter((candidate) => candidate.id !== tabId);
  tabs.splice(target, 0, tab);
  return replaceGroup(state, { ...group, tabs });
}

export function activateRelativeTab(state: ShellTabsState, delta: number, now: number): ShellTabsState {
  if (!Number.isFinite(delta)) return state;
  const group = activeGroup(state);
  const count = group.tabs.length;
  const current = group.tabs.findIndex((tab) => tab.id === group.activeTabId);
  const next = (((current + Math.trunc(delta)) % count) + count) % count;
  return activateTab(state, group.tabs[next].id, now);
}

export function activateTabAt(state: ShellTabsState, index: number, now: number): ShellTabsState {
  const group = activeGroup(state);
  const resolved = index === -1 ? group.tabs.length - 1 : index;
  if (!Number.isInteger(resolved) || resolved < 0 || resolved >= group.tabs.length) return state;
  return activateTab(state, group.tabs[resolved].id, now);
}

// ---------------------------------------------------------------------------
// Persistence
// ---------------------------------------------------------------------------

export function tabsStorageKey(projectKey: string): string {
  return `daena:tabs:${projectKey}`;
}

export function serializeTabsState(state: ShellTabsState): string {
  return JSON.stringify(state);
}

export function parseTabsState(raw: unknown): ShellTabsState | null {
  try {
    const value = typeof raw === "string" ? JSON.parse(raw) : raw;
    return parseStateValue(value);
  } catch {
    return null;
  }
}

export function assertTabsInvariants(state: ShellTabsState): void {
  if (state.version !== TABS_STATE_VERSION) {
    throw new Error(`Tabs state version must be ${TABS_STATE_VERSION}, got ${String(state.version)}`);
  }
  if (state.groups.length === 0) throw new Error("Tabs state must have at least one group");
  if (state.groups.length > 2) throw new Error("Tabs state cannot have more than two groups");
  if (!validSplitRatio(state.splitRatio)) throw new Error("Split ratio must be between zero and one");
  if (state.closed.length > CLOSED_TAB_LIMIT) {
    throw new Error(`Closed tabs exceed the limit of ${CLOSED_TAB_LIMIT}`);
  }

  const groupIds = new Set<string>();
  const tabIds = new Set<string>();
  for (const group of state.groups) {
    if (groupIds.has(group.id)) throw new Error(`Duplicate tab group id "${group.id}"`);
    groupIds.add(group.id);
    if (group.tabs.length === 0) throw new Error(`Tab group "${group.id}" has no tabs`);
    if (group.tabs.length > TAB_GROUP_LIMIT) throw new Error(`Tab group exceeds the limit of ${TAB_GROUP_LIMIT}`);
    if (!group.tabs.some((tab) => tab.id === group.activeTabId)) {
      throw new Error(`Tab group "${group.id}" active tab "${group.activeTabId}" is not in the group`);
    }
    let sawUnpinned = false;
    for (const tab of group.tabs) {
      if (tabIds.has(tab.id)) throw new Error(`Duplicate tab id "${tab.id}"`);
      tabIds.add(tab.id);
      if (!tab.pinned) {
        sawUnpinned = true;
      } else if (sawUnpinned) {
        throw new Error(`Pinned tab "${tab.id}" follows an unpinned tab in group "${group.id}"`);
      }
    }
  }
  if (
    state.groups.length === 2 &&
    sameLiveEntry(groupActiveTab(state.groups[0]).location, groupActiveTab(state.groups[1]).location)
  ) {
    throw new Error("Two groups cannot show the same entry");
  }
  if (!groupIds.has(state.activeGroupId)) {
    throw new Error(`Active tab group "${state.activeGroupId}" does not exist`);
  }
}

// ---------------------------------------------------------------------------
// Internal
// ---------------------------------------------------------------------------

function validSplitRatio(value: unknown): value is number {
  return isFiniteNumber(value) && value > 0 && value < 1;
}

function withoutTab(group: ShellTabGroup, index: number): ShellTabGroup | null {
  if (group.tabs.length === 1) return null;
  const tabs = group.tabs.filter((_, i) => i !== index);
  const activeTabId =
    group.activeTabId === group.tabs[index].id ? (tabs[index] ?? tabs[index - 1]).id : group.activeTabId;
  return { ...group, tabs, activeTabId };
}

function removeTab(state: ShellTabsState, group: ShellTabGroup, index: number, now?: number): ShellTabsState {
  const remaining = withoutTab(group, index);
  const groups = remaining
    ? replaceGroup(state, remaining).groups
    : state.groups.filter((candidate) => candidate.id !== group.id);
  return finishRemoval(state, groups, state.closed, now);
}

function finishRemoval(
  state: ShellTabsState,
  groups: ShellTabGroup[],
  closed: ShellTab[],
  now?: number,
): ShellTabsState {
  const activeGroupId = groups.some((group) => group.id === state.activeGroupId) ? state.activeGroupId : groups[0].id;
  const next = resolveExposedEntry({ ...state, groups, activeGroupId, closed }, state);
  if (now === undefined || activeTab(next).id === activeTab(state).id) return next;
  return activateTab(next, activeTab(next).id, now);
}

/**
 * A close or prune must remove its targets even if that exposes a duplicate.
 * Keep the existing editor, or the focused one on startup or if both changed.
 * Prefer another neighbour. If every remaining tab conflicts, keep them inactive
 * behind Home so neither the tabs nor the split are lost.
 */
function resolveExposedEntry(state: ShellTabsState, previous?: ShellTabsState): ShellTabsState {
  if (state.groups.length !== 2) return state;
  const focused = activeGroup(state);
  const other = conflictingEntryGroup(state, focused.id, groupActiveTab(focused).location);
  if (!other) return state;
  const otherKept = previous?.groups.some((group) => group.id === other.id && group.activeTabId === other.activeTabId);
  const affected = otherKept ? focused : other;
  const location = groupActiveTab(affected).location;
  const alternative = keptNeighbour(
    affected.tabs,
    affected.activeTabId,
    (tab) => !sameLiveEntry(location, tab.location),
  );
  if (alternative) return replaceGroup(state, { ...affected, activeTabId: alternative.id });

  const id = fallbackHomeId(state);
  const home = buildTab({ id, location: { kind: "home" }, title: "Home", icon: { kind: "home" } }, 0);
  // Only a conflicting persisted split can already be full after removal.
  const kept = affected.tabs.slice(0, TAB_GROUP_LIMIT - 1);
  const closed = pushClosed(state.closed, affected.tabs.slice(kept.length));
  return replaceGroup({ ...state, closed }, { ...affected, activeTabId: id, tabs: [...kept, home] });
}

// Tab ids double as native plugin instance ids. Keep the reducer deterministic
// and use a hex-only namespace distinct from the shell's random UUIDs.
function fallbackHomeId(state: ShellTabsState): string {
  let n = 0;
  let id: string;
  do {
    id = "daea-" + (n++).toString(16);
  } while (findTab(state, id) || state.closed.some((tab) => tab.id === id));
  return id;
}

function repairLegacyHomeIds(state: ShellTabsState) {
  // The parser owns these fresh tab objects. Old Home tabs can already
  // contain a plugin location or be waiting in the reopen stack.
  for (const group of state.groups) {
    for (const tab of group.tabs) {
      if (!/^home(?:-\d+)?$/.test(tab.id)) continue;
      const id = fallbackHomeId(state);
      if (group.activeTabId === tab.id) group.activeTabId = id;
      tab.id = id;
    }
  }
  for (const tab of state.closed) {
    if (/^home(?:-\d+)?$/.test(tab.id)) tab.id = fallbackHomeId(state);
  }
  return state;
}

function buildTab(tab: NewTab, lastActiveAt: number): ShellTab {
  return {
    id: tab.id,
    location: tab.location,
    history: copyHistory(tab.history ?? emptyShellNavigationHistory()),
    pinned: tab.pinned ?? false,
    title: tab.title,
    icon: tab.icon,
    lastActiveAt,
  };
}

function copyHistory(history: ShellNavigationHistory): ShellNavigationHistory {
  return { back: [...history.back], forward: [...history.forward] };
}

function replaceGroup(state: ShellTabsState, group: ShellTabGroup): ShellTabsState {
  return {
    ...state,
    groups: state.groups.map((candidate) => (candidate.id === group.id ? group : candidate)),
  };
}

function countPinned(tabs: ShellTab[]): number {
  return tabs.filter((tab) => tab.pinned).length;
}

function totalTabCount(state: ShellTabsState): number {
  return state.groups.reduce((count, group) => count + group.tabs.length, 0);
}

function keptNeighbour(tabs: ShellTab[], activeId: string, keep: (tab: ShellTab) => boolean): ShellTab | null {
  const index = tabs.findIndex((tab) => tab.id === activeId);
  if (index === -1) return tabs.find((tab) => keep(tab)) ?? null;
  return (
    tabs.slice(index + 1).find((tab) => keep(tab)) ??
    [...tabs.slice(0, index)].reverse().find((tab) => keep(tab)) ??
    null
  );
}

function pushClosed(closed: ShellTab[], tabs: ShellTab[]): ShellTab[] {
  return [...closed, ...tabs].slice(-CLOSED_TAB_LIMIT);
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.length > 0;
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === "number" && Number.isFinite(value);
}

function isStringOrNull(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((entry) => typeof entry === "string");
}

function isOptionalModuleState(value: unknown): boolean {
  return value === undefined || value === null || isPlainObject(value);
}

function isValidCollection(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    isPlainObject(value.query) &&
    isStringArray(value.expandedGroups) &&
    (value.collapsedGroups === undefined || isStringArray(value.collapsedGroups)) &&
    isFiniteNumber(value.scrollTop)
  );
}

function isValidPanes(value: unknown): boolean {
  return (
    isPlainObject(value) &&
    isFiniteNumber(value.collectionWidth) &&
    isFiniteNumber(value.contentWidth) &&
    isFiniteNumber(value.inspectorWidth) &&
    isFiniteNumber(value.viewportWidth)
  );
}

function parseLocation(value: unknown): ShellLocation | null {
  if (!isPlainObject(value)) return null;
  const kind = value.kind;
  if (kind === "home") return { ...value } as ShellLocation;
  if (kind === "settings" || kind === "project") {
    return isNonEmptyString(value.section) ? ({ ...value } as ShellLocation) : null;
  }
  if (kind === "plugin") {
    const valid =
      isNonEmptyString(value.key) &&
      isNonEmptyString(value.section) &&
      isStringOrNull(value.entityId) &&
      isFiniteNumber(value.surfaceScrollTop) &&
      isOptionalModuleState(value.moduleState);
    return valid ? ({ ...value } as ShellLocation) : null;
  }
  if (kind === "workspace") {
    const valid =
      isNonEmptyString(value.section) &&
      typeof value.view === "string" &&
      isStringOrNull(value.entityId) &&
      typeof value.writingView === "string" &&
      typeof value.timelineView === "string" &&
      isFiniteNumber(value.surfaceScrollTop) &&
      isValidCollection(value.collection) &&
      isValidPanes(value.panes) &&
      isOptionalModuleState(value.moduleState);
    return valid ? ({ ...value } as ShellLocation) : null;
  }
  return null;
}

function parseIcon(value: unknown): TabIcon | null {
  if (!isPlainObject(value)) return null;
  const kind = value.kind;
  if (kind === "home" || kind === "settings" || kind === "project") return { kind };
  if (kind === "section") {
    return isNonEmptyString(value.section) ? { kind, section: value.section as WorkspaceSection } : null;
  }
  if (kind === "entity") {
    return isNonEmptyString(value.section) && typeof value.entityType === "string"
      ? { kind, section: value.section as WorkspaceSection, entityType: value.entityType }
      : null;
  }
  if (kind === "plugin") {
    return isNonEmptyString(value.key) ? { kind, key: value.key } : null;
  }
  return null;
}

function parseHistory(value: unknown): ShellNavigationHistory {
  if (!isPlainObject(value) || !Array.isArray(value.back) || !Array.isArray(value.forward)) {
    return emptyShellNavigationHistory();
  }
  return {
    back: validLocations(value.back).slice(-SHELL_HISTORY_LIMIT),
    forward: validLocations(value.forward).slice(0, SHELL_HISTORY_LIMIT),
  };
}

function validLocations(entries: unknown[]): ShellLocation[] {
  const locations: ShellLocation[] = [];
  for (const entry of entries) {
    const location = parseLocation(entry);
    if (location) locations.push(location);
  }
  return locations;
}

function parseTab(value: unknown): ShellTab | null {
  if (!isPlainObject(value) || !isNonEmptyString(value.id)) return null;
  const location = parseLocation(value.location);
  if (!location) return null;
  return {
    id: value.id,
    location,
    history: parseHistory(value.history),
    pinned: typeof value.pinned === "boolean" ? value.pinned : false,
    title: typeof value.title === "string" ? value.title : "",
    icon: parseIcon(value.icon) ?? { kind: "home" },
    lastActiveAt: isFiniteNumber(value.lastActiveAt) ? value.lastActiveAt : 0,
  };
}

function parseGroupTabs(rawTabs: unknown, acceptedTabIds: Set<string>): ShellTab[] {
  const tabs: ShellTab[] = [];
  if (!Array.isArray(rawTabs)) return tabs;
  for (const raw of rawTabs) {
    const tab = parseTab(raw);
    if (!tab || acceptedTabIds.has(tab.id)) continue;
    acceptedTabIds.add(tab.id);
    tabs.push(tab);
  }
  return tabs;
}

function partitionPinned(tabs: ShellTab[]): ShellTab[] {
  return [...tabs.filter((tab) => tab.pinned), ...tabs.filter((tab) => !tab.pinned)];
}

function parseStateValue(value: unknown): ShellTabsState | null {
  if (
    !isPlainObject(value) ||
    (value.version !== 1 && value.version !== TABS_STATE_VERSION) ||
    !Array.isArray(value.groups)
  ) {
    return null;
  }

  const groupIds = new Set<string>();
  // Filled as tabs are accepted, so it ends up holding exactly the open tab ids.
  const openTabIds = new Set<string>();
  const groups: ShellTabGroup[] = [];

  for (const rawGroup of value.groups) {
    if (groups.length === 2) break;
    if (!isPlainObject(rawGroup)) continue;
    const id = rawGroup.id;
    if (!isNonEmptyString(id) || groupIds.has(id)) continue;
    const tabs = parseGroupTabs(rawGroup.tabs, openTabIds);
    if (tabs.length === 0) continue;
    groupIds.add(id);
    const ordered = partitionPinned(tabs);
    const rawActive = rawGroup.activeTabId;
    const activeTabId =
      typeof rawActive === "string" && ordered.some((tab) => tab.id === rawActive) ? rawActive : ordered[0].id;
    groups.push({ id, tabs: ordered, activeTabId });
  }
  if (groups.length === 0) return null;

  const rawActiveGroup = value.activeGroupId;
  const activeGroupId =
    typeof rawActiveGroup === "string" && groups.some((group) => group.id === rawActiveGroup)
      ? rawActiveGroup
      : groups[0].id;

  let closed: ShellTab[] = [];
  if (Array.isArray(value.closed)) {
    for (const raw of value.closed) {
      const tab = parseTab(raw);
      if (tab && !openTabIds.has(tab.id)) closed.push(tab);
    }
  }

  // v1 only displayed a single strip. Preserve its focused tab even for a legacy
  // payload with more than one group, and keep extra tabs in the same strip.
  if (value.version === 1 && groups.length > 1) {
    const focused = groups.find((group) => group.id === activeGroupId)!;
    const extra = groups.filter((group) => group !== focused).flatMap((group) => group.tabs);
    const tabs = partitionPinned([...focused.tabs, ...extra]);
    groups.splice(0, groups.length, { ...focused, tabs });
  }
  // Older releases allowed oversized strips. Keep the active tab and
  // recover displaced tabs through Reopen, including their pins and history.
  for (const group of groups) {
    if (group.tabs.length <= TAB_GROUP_LIMIT) continue;
    const overflow = group.tabs.splice(TAB_GROUP_LIMIT);
    const activeIndex = overflow.findIndex((tab) => tab.id === group.activeTabId);
    if (activeIndex !== -1) {
      const [active] = overflow.splice(activeIndex, 1);
      overflow.push(group.tabs.pop()!);
      group.tabs.push(active);
    }
    closed = pushClosed(closed, overflow);
  }
  return resolveExposedEntry(
    repairLegacyHomeIds({
      version: TABS_STATE_VERSION,
      groups,
      activeGroupId,
      splitRatio: value.version === 2 && validSplitRatio(value.splitRatio) ? value.splitRatio : DEFAULT_SPLIT_RATIO,
      closed: closed.slice(-CLOSED_TAB_LIMIT),
    }),
  );
}
