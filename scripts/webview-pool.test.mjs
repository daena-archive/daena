import assert from "node:assert/strict";
import {
  WEBVIEW_POOL_LIMIT,
  createWebviewFocusRouter,
  hasPaneControlFocus,
  createWebviewVisibility,
  mountWithPlan,
  emptyWebviewPool,
  evicted,
  findWebviewEntry,
  markReady,
  pruneHidden,
  prunePlugins,
  pruneTabs,
  removeWebviews,
  retainSet,
  runWebviewOperation,
  teardownWebview,
  touch,
  webviewMountKey,
  webviewRefs,
} from "../src/lib/plugins/webview-pool.ts";

function deepFreeze(value) {
  if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const key of Object.keys(value)) deepFreeze(value[key]);
  }
  return value;
}

const W = "daena.writing";
const L = "daena.language";
const ref = (instanceId, pluginId = W) => ({ pluginId, instanceId });
const ids = (refs) => refs.map((item) => `${item.pluginId}:${item.instanceId}`);

assert.equal(WEBVIEW_POOL_LIMIT, 5);

// touch: adds, refreshes, and resets readiness only when the mount key changes.
{
  const pool = deepFreeze(emptyWebviewPool);
  const first = touch(pool, ref("a"), "k1", 10);
  assert.deepEqual(first, [{ pluginId: W, instanceId: "a", mountKey: "k1", ready: false, lastUsedAt: 10 }]);
  assert.deepEqual(pool, [], "the input pool is not changed");

  const ready = markReady(first, ref("a"), true);
  assert.equal(findWebviewEntry(ready, ref("a")).ready, true);
  assert.equal(findWebviewEntry(first, ref("a")).ready, false, "markReady does not change its input");

  const again = touch(ready, ref("a"), "k1", 20);
  assert.equal(findWebviewEntry(again, ref("a")).ready, true, "same key keeps readiness");
  assert.equal(findWebviewEntry(again, ref("a")).lastUsedAt, 20);
  assert.equal(touch(again, ref("a"), "k1", 20), again, "an unchanged touch returns the same pool");

  const changed = touch(again, ref("a"), "k2", 30);
  assert.equal(findWebviewEntry(changed, ref("a")).ready, false, "a new mount key is a new document");
  assert.equal(findWebviewEntry(changed, ref("a")).mountKey, "k2");
}

// Keyed by (instance, plugin): the same tab id under two plugins is two entries.
{
  let pool = deepFreeze(emptyWebviewPool);
  pool = touch(pool, ref("a", W), "w", 1);
  pool = touch(pool, ref("a", L), "l", 2);
  assert.equal(pool.length, 2);
  pool = markReady(pool, ref("a", L), true);
  assert.equal(findWebviewEntry(pool, ref("a", W)).ready, false);
  assert.equal(findWebviewEntry(pool, ref("a", L)).ready, true);
}

// markReady: an unknown instance is ignored, and a no-op returns the same pool.
{
  const pool = deepFreeze(touch(emptyWebviewPool, ref("a"), "k", 1));
  assert.equal(markReady(pool, ref("zzz"), true), pool);
  assert.equal(markReady(pool, ref("a"), false), pool);
}

// A folded neighbour is still active. Reserve both labels even when neither has mounted yet.
{
  let pool = emptyWebviewPool;
  for (const [i, id] of ["a", "b", "c", "d", "e", "f"].entries()) pool = touch(pool, ref(id), "k", i);
  deepFreeze(pool);
  assert.deepEqual(ids(retainSet(pool, [])), [W + ":f", W + ":e", W + ":d"]);
  assert.deepEqual(ids(retainSet(pool, [ref("a")])), [W + ":a", W + ":f", W + ":e", W + ":d"]);
  const both = [ref("a"), ref("b")];
  assert.deepEqual(ids(retainSet(pool, both)), ids([...both, ref("f"), ref("e"), ref("d")]));
  assert.deepEqual(evicted(pool, retainSet(pool, both)), [ref("c")]);
  const live = [ref("new", L), ref("graph", "daena.lore")];
  assert.deepEqual(retainSet(emptyWebviewPool, live), live);
  assert.deepEqual(retainSet(pool, [live[0], ...live]), [...live, ref("f"), ref("e"), ref("d")]);
  assert.deepEqual(retainSet(pool, [ref("a", L), ref("a")]).slice(0, 2), [ref("a", L), ref("a")]);
  let tied = emptyWebviewPool;
  for (const id of ["a", "b", "c", "d"]) tied = touch(tied, ref(id), "k", 1);
  assert.deepEqual(retainSet(tied, []), [ref("d"), ref("c"), ref("b")]);
}

// The oldest mount may be the last editor used. Closing to Home must keep it and its late ready report.
{
  let pool = emptyWebviewPool;
  for (const [i, id] of ["right", "b", "c", "d", "left"].entries()) pool = touch(pool, ref(id), "k", i);
  const both = [ref("left"), ref("right")];
  assert.equal(pruneHidden(pool, both, both, 8), pool, "a fold changes no active label");
  pool = pruneHidden(pool, both, [ref("left")], 10);
  assert.deepEqual(retainSet(pool, [ref("left")]), [ref("left"), ref("right"), ref("d"), ref("c")]);
  pool = markReady(pool, ref("right"), true);
  assert.equal(findWebviewEntry(pool, ref("right")).ready, true);
  assert.equal(markReady(pool, ref("b"), true), pool, "a late ready cannot revive an evicted instance");
  assert.equal(
    pruneHidden(emptyWebviewPool, both, [], 11),
    emptyWebviewPool,
    "closing a tab never recreates a dropped label",
  );
}

// A detached mount finishes before its queued teardown and successor, even across a failed close.
{
  const order = [];
  const gate = Promise.withResolvers();
  const mounting = runWebviewOperation(async () => {
    order.push("mount");
    await gate.promise;
    order.push("adopted");
  });
  const closing = runWebviewOperation(async () => {
    order.push("close");
    throw Error("closed");
  });
  const remounting = runWebviewOperation(async () => {
    order.push("remount");
  });
  await Promise.resolve();
  assert.deepEqual(order, ["mount"]);
  gate.resolve();
  await Promise.all([mounting, assert.rejects(closing, /closed/), remounting]);
  assert.deepEqual(order, ["mount", "adopted", "close", "remount"]);
}

// evicted: what the host closes when only `retain` survives.
{
  let pool = emptyWebviewPool;
  for (const [i, id] of ["a", "b", "c", "d"].entries()) pool = touch(pool, ref(id), "k", i);
  deepFreeze(pool);
  const retain = retainSet(pool, []);
  assert.deepEqual(ids(evicted(pool, retain)), [`${W}:a`], "the least recently used hidden entry goes");
  assert.deepEqual(evicted(pool, webviewRefs(pool)), []);
  assert.deepEqual(ids(evicted(pool, [])), ids(webviewRefs(pool)));
  const dropped = removeWebviews(pool, evicted(pool, retain));
  assert.deepEqual(ids(webviewRefs(dropped)), [`${W}:b`, `${W}:c`, `${W}:d`]);
  assert.equal(removeWebviews(pool, []), pool);
  assert.equal(removeWebviews(pool, [ref("zzz")]), pool);
}

// pruneTabs: an entry lives only while its tab does.
{
  let pool = emptyWebviewPool;
  pool = touch(pool, ref("a"), "k", 1);
  pool = touch(pool, ref("b"), "k", 2);
  pool = touch(pool, ref("b", L), "k", 3);
  deepFreeze(pool);
  const pruned = pruneTabs(pool, new Set(["a"]));
  assert.deepEqual(ids(webviewRefs(pruned)), [`${W}:a`], "both plugins' instances of a closed tab go");
  assert.equal(pruneTabs(pool, new Set(["a", "b", "extra"])), pool, "nothing to prune returns the same pool");
  assert.deepEqual(pruneTabs(pool, new Set()), []);
  // The caller unmounts what pruning dropped.
  assert.deepEqual(ids(evicted(pool, webviewRefs(pruned))), [`${W}:b`, `${L}:b`]);
}

// A tab closed and reopened under the same id gets no stale entry back.
{
  let pool = touch(emptyWebviewPool, ref("a"), "k", 1);
  pool = markReady(pool, ref("a"), true);
  pool = pruneTabs(pool, new Set(["other"]));
  pool = touch(pool, ref("a"), "k", 9);
  assert.equal(findWebviewEntry(pool, ref("a")).ready, false, "a reopened tab starts not ready");
}

// prunePlugins: a disabled plugin leaves nothing behind.
{
  let pool = emptyWebviewPool;
  pool = touch(pool, ref("a", W), "k", 1);
  pool = touch(pool, ref("a", L), "k", 2);
  deepFreeze(pool);
  assert.deepEqual(ids(webviewRefs(prunePlugins(pool, new Set([L])))), [`${L}:a`]);
  assert.deepEqual(prunePlugins(pool, new Set()), []);
  assert.equal(prunePlugins(pool, new Set([W, L])), pool);
}

// webviewMountKey: unambiguous, and sensitive to every param.
{
  const base = webviewMountKey(W, { viewId: "editor", entityId: "e1", moduleState: "{}" });
  assert.equal(base, webviewMountKey(W, { viewId: "editor", entityId: "e1", moduleState: "{}" }));
  assert.notEqual(base, webviewMountKey(W, { viewId: "editor", entityId: "e2", moduleState: "{}" }));
  assert.notEqual(base, webviewMountKey(L, { viewId: "editor", entityId: "e1", moduleState: "{}" }));
  assert.notEqual(base, webviewMountKey(W, { viewId: "editor", entityId: "e1" }));
  assert.notEqual(webviewMountKey(W, { viewId: "" }), webviewMountKey(W), "undefined is not an empty string");
  assert.notEqual(
    webviewMountKey(W, { viewId: "a", mapEntityId: "b" }),
    webviewMountKey(W, { viewId: "ab" }),
    "values do not run together",
  );
}

// The host can reject bounds before touching an already ready, suspended child.
for (const pluginId of [W, L]) {
  const self = ref("a", pluginId);
  let pool = markReady(touch([], self, "key", 1), self, true);
  const attempt = (mount) => {
    const before = findWebviewEntry(pool, self);
    pool = markReady(pool, self, false);
    return mountWithPlan(
      {
        retain: [self],
        reuse: true,
        restoreReady() {
          if (before.ready) pool = markReady(pool, self, true);
        },
      },
      mount,
    );
  };
  await assert.rejects(
    attempt(async () => {
      throw new Error("bounds");
    }),
    /bounds/,
  );
  assert.equal(findWebviewEntry(pool, self).ready, true);
  assert.equal(await attempt(async () => "reused"), "reused");
  assert.equal(findWebviewEntry(pool, self).ready, true, "reuse issues no second ready event");
  await attempt(async () => "created");
  assert.equal(findWebviewEntry(pool, self).ready, false, "a replacement waits for its own ready event");
}

// The host can reject one visibility update and leave a native child above a modal.
// Drive retries manually so their ordering and cancellation are deterministic.
{
  const calls = [];
  const errors = [];
  let rejectHide = true;
  let rejectResize = false;
  let retry;
  const drain = () => runWebviewOperation(async () => {});
  const visibility = createWebviewVisibility(
    async () => {
      calls.push("resize");
      if (rejectResize) throw Error("bounds");
    },
    async (show) => {
      calls.push(show ? "show" : "hide");
      if (!show && rejectHide) throw Error("hide");
    },
    (error) => errors.push(error),
    (run) => {
      retry = run;
      return () => {
        retry = undefined;
      };
    },
  );
  visibility.update(true);
  await drain();
  visibility.update(false);
  await drain();
  assert.deepEqual(calls, ["resize", "show", "hide"]);
  assert.equal(errors.at(-1), "hide");
  rejectHide = false;
  retry();
  await drain();
  assert.equal(calls.at(-1), "hide", "failed hide retries without another prop change");
  assert.equal(errors.at(-1), "");
  calls.length = 0;
  rejectResize = true;
  visibility.update(true);
  await drain();
  retry();
  await drain();
  assert.deepEqual(calls, ["resize", "resize"], "no reveal with stale bounds");
  rejectResize = false;
  retry();
  await drain();
  assert.deepEqual(calls, ["resize", "resize", "resize", "show"]);
  assert.equal(errors.at(-1), "");
  visibility.update(false);
  await drain();
  rejectResize = true;
  visibility.update(true);
  await drain();
  assert.equal(typeof retry, "function");
  visibility.update(false);
  await drain();
  assert.equal(retry, undefined, "a superseded reveal cannot retry");
  visibility.update(true);
  await drain();
  visibility.dispose();
  assert.equal(retry, undefined, "no retry survives teardown");
}

// Losing bounds on a visible split must hide the old rectangle, even when the first hide fails.
{
  for (const failHide of [false, true]) {
    const calls = [];
    let failResize = false;
    let rejectHide = failHide;
    let retry;
    const drain = () => runWebviewOperation(async () => {});
    const visibility = createWebviewVisibility(
      async () => {
        if (failResize) throw Error("resize");
      },
      async (show) => {
        calls.push(show);
        if (!show && rejectHide) {
          rejectHide = false;
          throw Error("hide");
        }
      },
      () => {},
      (run) => {
        retry = run;
        return () => {
          retry = undefined;
        };
      },
    );
    visibility.update(true);
    await drain();
    failResize = true;
    visibility.resize();
    await drain();
    assert.deepEqual(calls, [true, false]);
    retry();
    await drain();
    assert.deepEqual(calls, failHide ? [true, false, false] : [true, false]);
    failResize = false;
    retry();
    await drain();
    assert.equal(calls.at(-1), true);
    visibility.dispose();
  }
}

// A failed suspension on Home cannot leave an orphan or hide the next adoption.
for (const persistent of [false, true]) {
  const calls = [];
  const teardown = runWebviewOperation(() =>
    teardownWebview(
      async () => {
        calls.push("suspend");
        if (persistent || calls.length === 1) throw Error("failed suspension");
      },
      async () => {
        calls.push("hide");
      },
      async () => {
        calls.push("unmount");
      },
    ),
  );
  const remount = runWebviewOperation(async () => {
    calls.push("adopt");
  });
  await Promise.all([teardown, remount]);
  assert.deepEqual(
    calls,
    persistent ? ["suspend", "hide", "suspend", "unmount", "adopt"] : ["suspend", "hide", "suspend", "adopt"],
  );
}

// A resize that starts with the old rectangle must finish before a reveal.
{
  let release;
  const pending = new Promise((resolve) => {
    release = resolve;
  });
  const calls = [];
  const visibility = createWebviewVisibility(
    async () => {
      calls.push("resize");
      await pending;
    },
    async (show) => calls.push(show ? "show" : "hide"),
    () => {},
  );
  visibility.update(true);
  await Promise.resolve();
  visibility.resize();
  release();
  await runWebviewOperation(async () => {});
  assert.deepEqual(calls, ["resize", "resize", "show"]);
  visibility.dispose();
}

// Native events cannot bubble to shell menus. Only visible, trusted pointer reports count as outside clicks.
{
  const owners = new Map([
    ["a", "left"],
    ["b", "right"],
  ]);
  const focused = [];
  let dismissed = 0;
  const router = createWebviewFocusRouter(
    ({ pluginId, instanceId }) => pluginId === W && owners.get(instanceId),
    (group) => focused.push(group),
    () => dismissed++,
  );
  const report = (id, kind, busy = true, plugin = W) => router.handle({ ...ref(id, plugin), kind }, busy);
  report("a", "focus");
  report("hidden", "pointerdown");
  report("a", "pointerdown", true, L);
  assert.equal(dismissed, 0);
  report("b", "pointerdown");
  report("a", "blur");
  assert.equal(dismissed, 1);
  assert.deepEqual(focused, []);
  router.resume();
  router.resume();
  assert.deepEqual(focused, ["right"], "only the last still-focused child wins after a save");
  report("a", "focus");
  report("a", "blur");
  router.resume();
  report("b", "focus");
  owners.delete("b");
  router.resume();
  assert.deepEqual(focused, ["right"], "blurred or removed children cannot steal focus");
  report("a", "pointerdown", false);
  assert.deepEqual(focused, ["right", "left"]);
  assert.equal(dismissed, 2);

  report("a", "focus");
  router.groupShortcut(100, {
    target: undefined,
    current: () => true,
    apply: async () => false,
    onError: assert.fail,
  });
  router.resume();
  router.handle({ ...ref("a"), kind: "focus", sentAt: 99 }, false);
  router.handle({ ...ref("a"), kind: "pointerdown", sentAt: 100 }, false);
  assert.deepEqual(focused, ["right", "left"], "a queued or delayed focus cannot undo a group shortcut");
  assert.equal(dismissed, 2);
  router.handle({ ...ref("a"), kind: "pointerdown", sentAt: 101 }, false);
  assert.deepEqual(focused, ["right", "left", "left"], "the next real click still changes groups");
  assert.equal(dismissed, 3);
}

{
  const drain = () => new Promise((resolve) => setImmediate(resolve));
  const selected = [];
  const router = createWebviewFocusRouter(
    (ref) => ref.instanceId,
    (id) => selected.push(id),
    () => {},
  );
  const request = (id, apply, current = () => true) =>
    router.groupShortcut(100, { target: ref(id), current, apply, onError: assert.fail });
  const calls = [];
  const started = Promise.withResolvers();
  const slow = Promise.withResolvers();
  request("left", () => {
    calls.push("left");
    started.resolve();
    return slow.promise;
  });
  await started.promise;
  request("right", async () => {
    calls.push("right");
    return true;
  });
  router.handle({ ...ref("left"), kind: "focus", sentAt: 101 }, false);
  await drain();
  assert.deepEqual(calls, ["left", "right"], "the latest focus request bypasses a slow reply");
  slow.resolve(true);
  await drain();
  router.handle({ ...ref("left"), kind: "focus", sentAt: 102 }, false);
  assert.deepEqual(selected, [], "a slow first responder cannot undo a newer shortcut");
  assert.deepEqual(calls, ["left", "right"]);

  let attempts = 0;
  const delayed = async () => ++attempts === 2;
  request("moved", delayed);
  await drain();
  router.shown(ref("other"));
  router.shown(ref("moved", L));
  await drain();
  assert.equal(attempts, 1, "only the requested child can retry focus");
  router.shown(ref("moved"));
  router.shown(ref("moved"));
  await drain();
  assert.equal(attempts, 2, "one successful reveal completes the pending move");

  attempts = 0;
  request("folded", async () => {
    if (!attempts) router.shown(ref("folded"));
    return delayed();
  });
  await drain();
  await drain();
  assert.equal(attempts, 2, "a reveal during the failed call is not lost");
  let active = true;
  request(
    "old",
    async () => {
      attempts++;
      return false;
    },
    () => active,
  );
  await drain();
  active = false;
  router.shown(ref("old"));
  await drain();
  assert.equal(attempts, 3, "navigation or a focused shell control cancels a pending reveal");
  request("moved", delayed);
  router.handle({ ...ref("other"), kind: "pointerdown", sentAt: 103 }, false);
  router.shown(ref("moved"));
  await drain();
  assert.deepEqual(selected, ["other"]);
  assert.equal(attempts, 3, "a click supersedes queued keyboard focus");

  const inFlight = Promise.withResolvers();
  const dispatched = Promise.withResolvers();
  let editorFocus = 0;
  router.groupShortcut(200, {
    target: ref("left"),
    current: () => true,
    apply: (at) => {
      dispatched.resolve(at);
      return inFlight.promise;
    },
    onFocused: () => editorFocus++,
    onError: assert.fail,
  });
  assert.equal(await dispatched.promise, 200);
  router.handle({ ...ref("right"), kind: "pointerdown", sentAt: 201 }, false);
  inFlight.resolve(true);
  await drain();
  assert.equal(editorFocus, 0, "a click cancels the editor handoff even during native focus");
  assert.equal(selected.at(-1), "right");
  request("old", async () => assert.fail("shell pointer must cancel queued focus"));
  assert.equal(router.shellPointer(250), true);
  router.handle({ ...ref("old"), kind: "focus", sentAt: 249 }, false);
  await drain();
  assert.equal(selected.at(-1), "right");

  const blocked = Promise.withResolvers();
  const lifecycle = runWebviewOperation(() => blocked.promise);
  try {
    router.groupShortcut(300, {
      target: ref("left"),
      current: () => true,
      apply: async () => true,
      onFocused: () => editorFocus++,
      onError: assert.fail,
    });
    await drain();
    assert.equal(editorFocus, 1, "a visible editor takes focus without waiting for unrelated native work");
    router.handle({ ...ref("stale"), kind: "focus", sentAt: 301 }, false);
    assert.equal(selected.at(-1), "right");
    router.handle({ ...ref("clicked"), kind: "pointerdown", sentAt: 302 }, false);
    assert.equal(selected.at(-1), "clicked", "a click after the shortcut survives delayed delivery");
    router.handle({ ...ref("older"), kind: "pointerdown", sentAt: 301 }, false);
    assert.equal(selected.at(-1), "clicked", "older clicks cannot reverse the last user interaction");
  } finally {
    blocked.resolve();
    await lifecycle;
  }
}

{
  const input = {};
  const divider = {};
  const panel = { contains: (node) => node === input || node === panel };
  assert.equal(hasPaneControlFocus(panel, divider), false, "the divider must give focus to the active pane");
  assert.equal(hasPaneControlFocus(panel, panel), false, "a fallback panel can retry its child");
  assert.equal(hasPaneControlFocus(panel, input), true, "preserve a control inside the active pane");
}

console.log("webview pool: ok");
