/**
 * The shell's record of the embedded plugin webviews it keeps alive (see docs/plans/keep-alive-webviews.md).
 *
 * The pool updates are pure and immutable. They return a new pool, or the same pool when nothing
 * changed, so a `$state` holding it does not invalidate for a no-op. The host stays the authority on which webviews
 * exist. This record decides which instances the shell asks the host to keep (`retainSet`) and which it unmounts
 * (`pruneTabs`, `prunePlugins`, `evicted`).
 */

export interface WebviewInstanceRef {
  pluginId: string;
  instanceId: string;
}

export interface WebviewPoolEntry extends WebviewInstanceRef {
  /** What the document was loaded with; see `webviewMountKey`. A different key means a new document. */
  mountKey: string;
  /** The instance reported ready since its document was last created. */
  ready: boolean;
  /** Milliseconds, supplied by the caller. */
  lastUsedAt: number;
}

export type WebviewPool = readonly WebviewPoolEntry[];

/** Up to two active groups, including a folded group, and three suspended documents. */
export const WEBVIEW_POOL_LIMIT = 5;
const HIDDEN_LIMIT = 3;

export interface WebviewMountPlan {
  retain: WebviewInstanceRef[];
  reuse: boolean;
  restoreReady?: () => void;
}

/** A rejected adoption can leave a live, already ready child behind for the next attempt. */
export async function mountWithPlan(plan: WebviewMountPlan | undefined, mount: () => Promise<"reused" | "created">) {
  let outcome: "reused" | "created" | undefined;
  try {
    outcome = await mount();
    return outcome;
  } finally {
    if (outcome !== "created") plan?.restoreReady?.();
  }
}

/** Each native mount sweeps other labels. Order it with teardown, including when a tab is quickly reopened. */
let pending = Promise.resolve();
export function runWebviewOperation(operation: () => Promise<void>): Promise<void> {
  const result = pending.then(operation);
  pending = result.catch(() => undefined);
  return result;
}

/** Run inside a single lifecycle operation. Even the fallback must finish
 * before another attachment can adopt the same native label. */
export async function teardownWebview(
  release: () => Promise<void>,
  hide: () => Promise<void>,
  unmount: () => Promise<void>,
) {
  try {
    await release();
  } catch {
    // A failed suspend can leave an interactive child over the next surface.
    await hide().catch(() => undefined);
    try {
      await release();
    } catch {
      await unmount();
    }
  }
}

/** Reconcile one attachment with the host. Resize and visibility share the
 * lifecycle queue so a reveal cannot overtake a resize, suspend or teardown. */
export function createWebviewVisibility(
  syncBounds: () => Promise<void>,
  setVisible: (visible: boolean) => Promise<void>,
  reportError: (message: string) => void,
  scheduleRetry: (run: () => void, delay: number) => () => void = (run, delay) => {
    const timer = setTimeout(run, delay);
    return () => clearTimeout(timer);
  },
) {
  let desired: boolean | undefined;
  let applied: boolean | undefined;
  let cancelRetry: (() => void) | undefined;
  let delay = 50;
  let queued = false;

  function resetRetry() {
    cancelRetry?.();
    cancelRetry = undefined;
    delay = 50;
  }

  function sync() {
    if (queued || cancelRetry || desired === undefined) return;
    queued = true;
    void runWebviewOperation(async () => {
      queued = false;
      const reveal = desired;
      if (reveal === undefined) return;
      let measuring = reveal;
      try {
        if (reveal) await syncBounds();
        measuring = false;
        // If another resize arrived while awaiting IPC, let the queued
        // measurement finish before exposing the child.
        if (desired !== reveal || (reveal && queued)) return;
        if (applied !== reveal) {
          await setVisible(reveal);
          applied = reveal;
        }
        resetRetry();
        reportError("");
      } catch (cause) {
        // A failed command may have partially applied. Reassert the current
        // state on retry, unless a new visibility request already superseded it.
        if (!measuring) {
          applied = undefined;
        } else if (applied !== false) {
          // An already visible child can now overlap its neighbour. Retry
          // the hide too if the host cannot confirm it.
          try {
            await setVisible(false);
            applied = false;
          } catch {
            applied = undefined;
          }
        }
        if (desired !== reveal || queued) return;
        reportError(cause instanceof Error ? cause.message : String(cause));
        cancelRetry = scheduleRetry(() => {
          cancelRetry = undefined;
          sync();
        }, delay);
        delay = Math.min(1000, delay * 2);
      }
    });
  }

  return {
    update(visible: boolean) {
      if (desired === visible) return;
      desired = visible;
      resetRetry();
      sync();
    },
    resize() {
      if (desired) sync();
    },
    dispose() {
      desired = undefined;
      resetRetry();
    },
  };
}

export const emptyWebviewPool: WebviewPool = [];

export function sameWebviewInstance(a: WebviewInstanceRef, b: WebviewInstanceRef): boolean {
  return a.instanceId === b.instanceId && a.pluginId === b.pluginId;
}

/** A pane's own control should keep its caret. A divider, rail or tab
 * strip outside the pane still needs to hand off keyboard focus. */
export function hasPaneControlFocus(panel: HTMLElement, active: Element | null): boolean {
  return active !== panel && panel.contains(active);
}

interface GroupFocusRequest {
  target: WebviewInstanceRef | undefined;
  current: () => boolean;
  apply: (requestedAt: number) => Promise<boolean>;
  onFocused?: () => void;
  onError: (cause: unknown) => void;
}

/** A child can gain keyboard focus while another group is still saving. Resolve
 * its owner again after navigation, since the tab may have moved or disappeared. */
export function createWebviewFocusRouter<T>(
  visibleOwner: (ref: WebviewInstanceRef) => T | undefined,
  focus: (owner: T) => void,
  dismissPopovers: () => void,
) {
  let pending: WebviewInstanceRef | undefined;
  let intentAt = 0;
  let passiveAfter = 0;
  let requested: GroupFocusRequest | undefined;
  // Only retries for the same request must wait for each other. The host
  // checks both visibility and intent time before moving native focus.
  let focusQueue = Promise.resolve();

  function cancelShortcut() {
    requested = undefined;
  }

  function currentRequest() {
    if (requested && !requested.current()) cancelShortcut();
    return requested;
  }

  function attempt(request: GroupFocusRequest) {
    const requestedAt = intentAt;
    focusQueue = focusQueue.then(async () => {
      if (currentRequest() !== request) return;
      try {
        const childFocused = await request.apply(requestedAt);
        if (currentRequest() !== request) return;
        // A hidden child falls back to the shell. Its next successful reveal
        // retries this same request, even if it arrived during the IPC call.
        if (request.target && !childFocused) return;
        passiveAfter = Date.now();
        if (childFocused) request.onFocused?.();
        cancelShortcut();
      } catch (cause) {
        if (currentRequest() !== request) return;
        cancelShortcut();
        request.onError(cause);
      }
    });
  }

  return {
    cancelShortcut,
    shellPointer(now: number) {
      const interrupted = !!requested;
      intentAt = now;
      pending = undefined;
      cancelShortcut();
      return interrupted;
    },
    groupShortcut(now: number, request: GroupFocusRequest) {
      intentAt = now;
      pending = undefined;
      requested = request;
      focusQueue = Promise.resolve();
      attempt(request);
    },
    shown(ref: WebviewInstanceRef) {
      const request = currentRequest();
      if (request?.target && sameWebviewInstance(request.target, ref)) attempt(request);
    },
    handle(payload: unknown, busy: boolean) {
      const { pluginId, instanceId, kind, sentAt } = (payload ?? {}) as Partial<WebviewInstanceRef> & {
        kind?: unknown;
        sentAt?: unknown;
      };
      // IPC completion only fences passive reports. A click can happen
      // after the shortcut but reach the shell after its reply.
      if (typeof sentAt === "number" && (sentAt <= intentAt || (kind !== "pointerdown" && sentAt <= passiveAfter)))
        return;
      if (typeof pluginId !== "string" || typeof instanceId !== "string") return;
      const ref = { pluginId, instanceId };
      if (kind === "blur") {
        if (pending && sameWebviewInstance(pending, ref)) pending = undefined;
        return;
      }
      if (kind !== "pointerdown" && kind !== "focus") return;
      const owner = visibleOwner(ref);
      if (!owner) return;
      // A superseded native call can produce a fresh focus event after
      // the next chord. A real click, however, starts a new interaction.
      if (kind === "focus" && currentRequest()) return;
      if (kind === "pointerdown") {
        if (typeof sentAt === "number") intentAt = sentAt;
        cancelShortcut();
        dismissPopovers();
      }
      pending = busy ? ref : undefined;
      if (!busy) focus(owner);
    },
    resume() {
      if (!pending) return;
      const owner = visibleOwner(pending);
      pending = undefined;
      if (owner) focus(owner);
    },
  };
}

/**
 * Everything the document reads once at load: the plugin, the view and every mount param. The host builds its own
 * key from the same values; this one only tells the shell when a pooled entry stopped matching.
 */
export function webviewMountKey(
  pluginId: string,
  params: {
    viewId?: string;
    mapEntityId?: string;
    linkId?: string;
    entityId?: string;
    moduleState?: string;
  } = {},
): string {
  return JSON.stringify([
    pluginId,
    params.viewId ?? null,
    params.mapEntityId ?? null,
    params.linkId ?? null,
    params.entityId ?? null,
    params.moduleState ?? null,
  ]);
}

export function findWebviewEntry(pool: WebviewPool, ref: WebviewInstanceRef): WebviewPoolEntry | undefined {
  return pool.find((entry) => sameWebviewInstance(entry, ref));
}

export function webviewRefs(pool: WebviewPool): WebviewInstanceRef[] {
  return pool.map(({ pluginId, instanceId }) => ({ pluginId, instanceId }));
}

/**
 * Records that `ref` was mounted or shown at `now`. An unknown instance is added, not ready. A known one keeps its
 * `ready` flag when its mount key is unchanged and loses it when the key changed, because that is a new document.
 */
export function touch(pool: WebviewPool, ref: WebviewInstanceRef, mountKey: string, now: number): WebviewPool {
  const existing = findWebviewEntry(pool, ref);
  if (!existing) {
    return [...pool, { pluginId: ref.pluginId, instanceId: ref.instanceId, mountKey, ready: false, lastUsedAt: now }];
  }
  const keyChanged = existing.mountKey !== mountKey;
  if (!keyChanged && existing.lastUsedAt === now) return pool;
  return pool.map((entry) =>
    entry === existing ? { ...entry, mountKey, ready: keyChanged ? false : entry.ready, lastUsedAt: now } : entry,
  );
}

/** Sets the `ready` flag of a known instance. An unknown instance is left out, not added. */
export function markReady(pool: WebviewPool, ref: WebviewInstanceRef, ready: boolean): WebviewPool {
  const existing = findWebviewEntry(pool, ref);
  if (!existing || existing.ready === ready) return pool;
  return pool.map((entry) => (entry === existing ? { ...entry, ready } : entry));
}

/** Protect both groups before filling the hidden slots. Later insertions win ties. */
export function retainSet(pool: WebviewPool, shown: readonly WebviewInstanceRef[]): WebviewInstanceRef[] {
  const active = shown.filter((ref, i) => shown.findIndex((item) => sameWebviewInstance(item, ref)) === i);
  const others = pool
    .map((entry, index) => ({ entry, index }))
    .filter(({ entry }) => !active.some((ref) => sameWebviewInstance(entry, ref)))
    .sort((a, b) => b.entry.lastUsedAt - a.entry.lastUsedAt || b.index - a.index)
    .slice(0, HIDDEN_LIMIT)
    .map(({ entry }) => ({ pluginId: entry.pluginId, instanceId: entry.instanceId }));
  return [...active, ...others].slice(0, WEBVIEW_POOL_LIMIT);
}

/** An editor used throughout several tab switches on its neighbour becomes the newest hidden document on departure. */
export function pruneHidden(
  pool: WebviewPool,
  previous: readonly WebviewInstanceRef[],
  shown: readonly WebviewInstanceRef[],
  now: number,
) {
  let next = pool;
  for (const ref of previous) {
    if (shown.some((current) => sameWebviewInstance(current, ref))) continue;
    const entry = findWebviewEntry(next, ref);
    if (entry) next = touch(next, ref, entry.mountKey, now);
  }
  return removeWebviews(next, evicted(next, retainSet(next, shown)));
}

/** Entries the host closes when only `retain` survives. */
export function evicted(pool: WebviewPool, retain: readonly WebviewInstanceRef[]): WebviewInstanceRef[] {
  return webviewRefs(pool.filter((entry) => !retain.some((kept) => sameWebviewInstance(entry, kept))));
}

/** Drops the given instances. */
export function removeWebviews(pool: WebviewPool, refs: readonly WebviewInstanceRef[]): WebviewPool {
  if (refs.length === 0) return pool;
  const next = pool.filter((entry) => !refs.some((ref) => sameWebviewInstance(entry, ref)));
  return next.length === pool.length ? pool : next;
}

/** Keeps only instances whose tab is still open. The instance id is the tab id. */
export function pruneTabs(pool: WebviewPool, liveTabIds: ReadonlySet<string>): WebviewPool {
  const next = pool.filter((entry) => liveTabIds.has(entry.instanceId));
  return next.length === pool.length ? pool : next;
}

/** Keeps only instances of plugins that are still enabled. */
export function prunePlugins(pool: WebviewPool, enabledPluginIds: ReadonlySet<string>): WebviewPool {
  const next = pool.filter((entry) => enabledPluginIds.has(entry.pluginId));
  return next.length === pool.length ? pool : next;
}
