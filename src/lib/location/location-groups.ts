import type { LocationStore } from "./location-store.svelte";
import type { ShellLocation, ShellNavigationHistory } from "../navigation/history.ts";
import { recordShellLocation } from "../navigation/history.ts";
import {
  activeTab,
  conflictingEntryGroup,
  focusGroup,
  groupActiveTab,
  liveEntryId,
  openTab,
  updateTab,
  type ShellTab,
  type ShellTabsState,
} from "../navigation/tabs.ts";

type GroupHost = {
  read(): ShellTabsState;
  write(state: ShellTabsState): void;
  create(groupId: string): LocationStore;
  presentation(store: LocationStore): Pick<ShellTab, "title" | "icon">;
  canLeaveSettings(store: LocationStore): Promise<boolean>;
};

/** Group membership, not focus or visibility, determines the lifetime of an editor. */
export class LocationGroups {
  private readonly host: GroupHost;
  private readonly stores = new Map<string, LocationStore>();
  private readonly pendingEntries = new Map<string, string>(); // entry id → destination group

  constructor(host: GroupHost) {
    this.host = host;
    for (const group of host.read().groups) this.stores.set(group.id, host.create(group.id));
  }

  get(groupId: string): LocationStore {
    const store = this.stores.get(groupId);
    if (!store) throw new Error(`Missing location for group ${groupId}`);
    return store;
  }

  all() {
    return this.host.read().groups.map((group) => this.get(group.id));
  }

  forInstance(instanceId: string) {
    const group = this.host.read().groups.find((group) => group.activeTabId === instanceId);
    return group && this.stores.get(group.id);
  }

  owner(store: LocationStore) {
    return this.host.read().groups.find((group) => this.stores.get(group.id) === store);
  }

  tab(store: LocationStore) {
    const group = this.owner(store);
    return group?.tabs.find((tab) => tab.id === group.activeTabId);
  }

  setHistory(store: LocationStore, history: ShellNavigationHistory) {
    const tab = this.tab(store);
    if (tab) this.host.write(updateTab(this.host.read(), tab.id, { history }));
  }

  record(store: LocationStore, departure: ShellLocation) {
    const tab = this.tab(store);
    if (tab && !store.restoring) this.setHistory(store, recordShellLocation(tab.history, departure));
  }

  /** Direct navigation may be ahead of the last debounced snapshot. */
  redirectEntry(store: LocationStore, entityId: string): boolean {
    const owner = this.owner(store);
    return !owner || this.redirectConflict(owner.id, entityId);
  }

  private redirectConflict(groupId: string, entityId: string, departing: LocationStore[] = []) {
    const state = this.host.read();
    let owner = this.pendingEntries.get(entityId);
    if (owner === groupId) return false;
    if (owner === undefined) {
      const other = state.groups.find((group) => group.id !== groupId);
      if (!other) return false;
      const store = this.get(other.id);
      if (departing.includes(store) || liveEntryId(store.currentShellLocation()) !== entityId) return false;
      owner = other.id;
    }
    this.host.write(focusGroup(state, owner, Date.now()));
    return true;
  }

  // After the guards pass, keep the destination owned through native teardown and async restore.
  private async withTargets<T>(targets: Map<string, string>, run: () => Promise<T>): Promise<T> {
    for (const [entry, group] of targets) this.pendingEntries.set(entry, group);
    try {
      return await run();
    } finally {
      for (const entry of targets.keys()) this.pendingEntries.delete(entry);
    }
  }

  async navigate<T>(store: LocationStore, entityId: string | undefined, run: () => Promise<T>): Promise<T | null> {
    const owner = this.owner(store);
    if (!owner) return null;
    const canOpen = () =>
      this.owner(store)?.activeTabId === owner.activeTabId &&
      owner.id === this.host.read().activeGroupId &&
      (entityId === undefined || !this.redirectEntry(store, entityId));
    if (!canOpen() || (await this.guard([store])) || !canOpen()) return null;
    const targets = new Map<string, string>();
    if (entityId !== undefined) targets.set(entityId, owner.id);
    return this.withTargets(targets, run);
  }

  snapshot() {
    const state = this.host.read();
    // Read both locations before checking ownership. One editor may have left an
    // entry that the other has opened since the last persisted snapshot.
    const groups = state.groups.map((group) => {
      const store = this.get(group.id);
      if (store.restoring) return group;
      const location = store.currentShellLocation();
      const tabs = group.tabs.map((tab) =>
        tab.id === group.activeTabId ? { ...tab, location, ...this.host.presentation(store) } : tab,
      );
      return { ...group, tabs };
    });
    const next = { ...state, groups };
    return conflictingEntryGroup(next, next.activeGroupId, activeTab(next).location) ? state : next;
  }

  /** Flush every editor even if the first one is dirty. No prompts during beforeunload. */
  hasPendingChanges() {
    const stores = this.all();
    for (const store of stores) {
      store.editorRef?.flushPendingChanges();
      store.flushDateFieldDirty();
    }
    return stores.some((store) => store.hasUnsavedChanges || store.hasDirtyMap());
  }

  /** No surface may be detached until the last affected editor has agreed. */
  async guard(stores = this.all()): Promise<"save" | "language" | "map" | "settings" | null> {
    for (const store of stores) {
      if (!(await store.flushAutoSave())) return "save";
      if (!(await store.canLeaveLanguageSection())) return "language";
      if (!(await store.resolveDirtyMapSession())) return "map";
      if (store.showSettings && !(await this.host.canLeaveSettings(store))) return "settings";
    }
    return null;
  }

  /** Finish an approved leave before the destination runs its own navigation. */
  async release(store: LocationStore) {
    // Dismiss the approved settings panel once. Its dirty check remains registered until unmount.
    store.showSettings = false;
    await store.releasePluginView();
  }

  /** Keep history callbacks received during a save, a prompt or native teardown.
   * The reducer may have moved or closed a tab, so follow its id across groups and the closed stack. */
  private commit(initial: ShellTabsState, next: ShellTabsState) {
    const current = this.host.read();
    if (current !== initial) {
      const histories = new Map(
        current.groups.flatMap((group) => group.tabs.map((tab) => [tab.id, tab.history] as const)),
      );
      const refresh = (tab: ShellTab) => {
        const history = histories.get(tab.id);
        return history && history !== tab.history ? { ...tab, history } : tab;
      };
      next = {
        ...next,
        groups: next.groups.map((group) => ({ ...group, tabs: group.tabs.map(refresh) })),
        closed: next.closed.map(refresh),
      };
    }
    this.install(next);
  }

  /** Open a copy for navigation only after checking the target and guarding the origin. */
  async openNewTab(
    store: LocationStore,
    id: string,
    options: { position?: "after-active" | "end"; entityId?: string },
    navigate: () => Promise<void>,
  ): Promise<ShellTab | null> {
    return this.navigate(store, options.entityId, async () => {
      const initial = this.host.read();
      const before = this.snapshot();
      const origin = activeTab(before);
      const next = openTab(before, { id, location: origin.location, title: "", icon: origin.icon }, Date.now(), {
        position: options.position,
      });
      if (next === before) return null;
      await this.release(store);
      this.commit(initial, next);
      await navigate();
      return origin;
    });
  }

  /** For startup or a project reset after the shell-wide guards have passed. */
  install(state: ShellTabsState) {
    for (const [id, store] of this.stores) {
      if (state.groups.some((group) => group.id === id)) continue;
      this.stores.delete(id);
      store.destroy();
    }
    for (const group of state.groups) {
      if (!this.stores.has(group.id)) this.stores.set(group.id, this.host.create(group.id));
    }
    this.host.write(state);
  }

  async restore(groupId: string) {
    const store = this.get(groupId);
    const tab = this.tab(store)!;
    await store.restoreShellLocation(tab.location);
  }

  async apply(change: (state: ShellTabsState) => ShellTabsState): Promise<boolean> {
    const initial = this.host.read();
    const before = this.snapshot();
    const next = change(before);
    if (next === before) return false;
    const changed = (id: string) =>
      before.groups.find((group) => group.id === id)?.activeTabId !==
      next.groups.find((group) => group.id === id)?.activeTabId;
    const departing = before.groups.filter((group) => changed(group.id)).map((group) => this.get(group.id));
    const arriving = next.groups.filter((group) => changed(group.id));
    if (await this.guard(departing)) return false;
    // Recheck against the live peer after all saves and prompts. A group that
    // also departs may hand its entry to the destination in the same move.
    const targets = new Map<string, string>();
    for (const group of arriving) {
      const id = liveEntryId(groupActiveTab(group).location);
      if (id === null) continue;
      if (this.redirectConflict(group.id, id, departing)) return false;
      targets.set(id, group.id);
    }
    return this.withTargets(targets, async () => {
      for (const store of departing) await this.release(store);
      this.commit(initial, next);
      for (const group of arriving) await this.restore(group.id);
      if (arriving.length) this.host.write(this.snapshot());
      return true;
    });
  }

  destroy() {
    for (const store of this.stores.values()) store.destroy();
    this.stores.clear();
  }
}
