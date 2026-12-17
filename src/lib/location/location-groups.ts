import type { WebviewInstanceRef } from "../plugins/webview-pool.ts";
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
  moveTabToGroup,
  TAB_GROUP_LIMIT,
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
  hideWebviews(stores: LocationStore[]): Promise<boolean>;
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

  /** External windows have no instance. Embedded publishers must match both the active tab and its current plugin. */
  forWebview(shown: readonly WebviewInstanceRef[], pluginId: string, payload: unknown) {
    if (typeof payload !== "object" || payload === null) return;
    const { instanceId } = payload as { instanceId?: unknown };
    if (instanceId == null) return this.get(this.host.read().activeGroupId);
    if (
      typeof instanceId !== "string" ||
      !shown.some((ref) => ref.pluginId === pluginId && ref.instanceId === instanceId)
    )
      return;
    return this.forInstance(instanceId);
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

  /** Home, settings and Tree can uncover a selection without restoring a tab. */
  entrySaved(source: LocationStore, entityId: string) {
    if (!this.owner(source)) return;
    for (const store of this.all()) {
      if (store === source || store.selected?.id !== entityId) continue;
      if (liveEntryId(store.currentShellLocation()) === entityId || !this.draftsClean([store])) continue;
      // The load token protects subsequent navigation. A failed read sets
      // selectedLoadError on the covered editor and blocks edits there.
      void store.loadSelectedState(store.selected).catch(() => {});
    }
  }

  /** A covered selection can be revealed again without a lookup or tab restore. */
  entryRemoved(entityId: string) {
    for (const store of this.all()) {
      if (store.selected?.id === entityId) store.clearSelection();
      if (store.loreWikiEntityId === entityId) store.loreWikiEntityId = null;
      if (store.treeRootId === entityId) {
        store.treeRootId = null;
        store.treeSession = null;
        store.treeRestoreNonce += 1;
      }
    }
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

  /** Drain debounced input synchronously so an edit during an awaited save cannot be missed. */
  draftsClean(stores = this.all()) {
    for (const store of stores) {
      store.editorRef?.flushPendingChanges();
      store.flushDateFieldDirty();
    }
    return stores.every((store) => !store.hasUnsavedChanges && !store.hasPendingWritingDraft);
  }

  /** Keep both bridges connected until the host has stopped input and each
   * departing editor has confirmed edits made during the other group's guard. */
  async finishNativeEdits(stores = this.all()) {
    if (!(await this.host.hideWebviews(stores))) return false;
    const saved = await Promise.all(
      stores.map(async (store) => {
        if (store.languageWebview.mounted && !(await store.canLeaveLanguageSection(true))) return false;
        return store.confirmWritingEdits();
      }),
    );
    return saved.every(Boolean) && this.draftsClean(stores);
  }

  /** Project exports need saved drafts from both groups without running leave prompts. */
  async flushDrafts() {
    const stores = this.all();
    for (const store of stores) {
      if (!(await store.flushAutoSave())) return false;
    }
    return this.draftsClean(this.all());
  }

  hasPendingChanges() {
    const stores = this.all();
    return !this.draftsClean(stores) || stores.some((store) => store.hasDirtyMap());
  }

  /** No surface may be detached until the last affected editor has agreed. */
  async guard(stores = this.all()): Promise<"save" | "language" | "map" | "settings" | null> {
    for (const store of stores) {
      if (!(await store.flushAutoSave())) return "save";
      if (!(await store.canLeaveLanguageSection())) return "language";
      if (!(await store.resolveDirtyMapSession())) return "map";
      if (store.showSettings && !(await this.host.canLeaveSettings(store))) return "settings";
    }
    return this.draftsClean(stores) ? null : "save";
  }

  /** Finish an approved leave before the destination runs its own navigation. */
  async release(store: LocationStore) {
    // Dismiss the approved settings panel once. Its dirty check remains registered until unmount.
    store.showSettings = false;
    await store.releasePluginView();
  }

  private async commit(initial: ShellTabsState, next: ShellTabsState, departing: LocationStore[]) {
    const native = departing.filter((store) => store.writingWebview.mounted || store.languageWebview.mounted);
    return this.withConfirmedWebviews(
      native,
      "The tab stayed open because the last edits could not be confirmed.",
      () => this.installAfterRelease(initial, next, departing),
    );
  }

  /** Keep input stopped through the destructive operation, including its IPC. */
  async withConfirmedWebviews(native: LocationStore[], failure: string, run: () => Promise<boolean>) {
    for (const store of native) store.webviewFrozen = true;
    try {
      if (native.length && !(await this.finishNativeEdits(native))) {
        native[0].ctx.setError(failure);
        return false;
      }
      return await run();
    } finally {
      for (const store of native) store.webviewFrozen = false;
    }
  }

  private async installAfterRelease(initial: ShellTabsState, next: ShellTabsState, departing: LocationStore[]) {
    const surfaces = departing.map(({ showSettings, editorFullscreen, hostView, sandboxView }) => ({
      showSettings,
      editorFullscreen,
      hostView,
      sandboxView,
    }));
    for (const store of departing) await this.release(store);

    // A move can destroy the source editor. Drain both editors after the last
    // await and keep this check synchronous with install. On cancellation,
    // remount the old surfaces without loading over the new draft.
    if (!this.draftsClean(departing)) {
      departing.forEach((store, i) => Object.assign(store, surfaces[i]));
      return false;
    }

    // Keep history callbacks received during a save, prompt or native teardown.
    // Follow moved or closed tabs by id across groups and the closed stack.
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
    return true;
  }

  /** Opening to the side leaves the source editor in place. Only the destination can need a save. */
  async openToSide(
    store: LocationStore,
    id: string,
    entityId: string | undefined,
    navigate: (target: LocationStore) => Promise<void>,
  ) {
    const source = this.owner(store);
    if (!source) return false;
    const other = this.host.read().groups.find((group) => group.id !== source.id);
    const canOpen = () => {
      const state = this.host.read();
      if (this.owner(store)?.activeTabId !== source.activeTabId || state.activeGroupId !== source.id) return false;
      if (entityId === undefined) return true;
      if (liveEntryId(store.currentShellLocation()) === entityId) return false;
      return !this.redirectEntry(store, entityId);
    };
    if (!canOpen()) return false;
    if (other && (other.tabs.length >= TAB_GROUP_LIMIT || (await this.guard([this.get(other.id)])) || !canOpen()))
      return false;
    const initial = this.host.read();
    const before = this.snapshot();
    const now = Date.now();
    const home = { id, location: { kind: "home" }, title: "Home", icon: { kind: "home" } } as const;
    const next = other
      ? openTab(focusGroup(before, other.id), home, now)
      : moveTabToGroup(openTab(before, home, now, { activate: false }), id, "new-right", now);
    if (activeTab(next).id !== id) return false;
    const targets = new Map<string, string>();
    if (entityId !== undefined) targets.set(entityId, next.activeGroupId);
    return this.withTargets(targets, async () => {
      if (!(await this.commit(initial, next, other ? [this.get(other.id)] : []))) return false;
      const target = this.get(next.activeGroupId);
      // A new tab starts at Home, without inheriting a selection from the covered tab.
      if (target.selected) target.clearSelection();
      target.loreWikiOpen = false;
      target.loreWikiEntityId = null;
      target.housesView = "houses";
      target.projectHomeOpen = true;
      await navigate(target);
      this.host.write(this.snapshot());
      return true;
    });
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
      if (!(await this.commit(initial, next, [store]))) return null;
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
      if (!(await this.commit(initial, next, departing))) return false;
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
