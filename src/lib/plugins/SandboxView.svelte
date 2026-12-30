<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { project } from "$lib/project/client";
import {
  createWebviewVisibility,
  mountWithPlan,
  runWebviewOperation,
  teardownWebview,
  webviewMountKey,
  type WebviewMountPlan,
  type WebviewInstanceRef,
} from "$lib/plugins/webview-pool";

let {
  pluginId,
  instanceId,
  viewId,
  title,
  mapEntityId,
  linkId,
  entityId,
  moduleState,
  holdMount = false,
  visible = true,
  pooled = false,
  prepareMount,
  onmounted,
}: {
  pluginId: string;
  instanceId: string;
  viewId?: string;
  title: string;
  mapEntityId?: string;
  linkId?: string;
  entityId?: string;
  moduleState?: Record<string, unknown> | null;
  /**
   * While true, the webview is not created yet. The shell sets it during a tab switch: the active tab (and so
   * `instanceId`) changes before the target location is restored, and a view that is about to be replaced must
   * not create a webview for the wrong tab.
   */
  holdMount?: boolean;
  visible?: boolean;
  /**
   * The shell keeps this instance alive in its webview pool. The mount then adopts a live webview with the same
   * mount params instead of recreating it, and teardown suspends (hides) the instance instead of closing it. The
   * shell unmounts it when its tab goes away. Unpooled views create fresh and close on teardown.
   */
  pooled?: boolean;
  /**
   * Called right before the host mount, with this instance and its mount key. `retain` names the instances that
   * survive the mount; the host closes every other embedded webview. `reuse` (pooled views only) asks the host to
   * adopt a live webview with these params; the shell sets it only for an instance its pool already knew with the
   * same key, so a stale label left by a closed tab is never adopted. Without it, a pooled view retains itself
   * alone and asks for no reuse, and an unpooled view retains nothing.
   */
  prepareMount?: (self: WebviewInstanceRef, mountKey: string) => WebviewMountPlan;
  /** Pooled only. Called once the host mounted this instance, and says whether it adopted a live webview. */
  onmounted?: (outcome: "reused" | "created", self: WebviewInstanceRef, mountKey: string) => void;
} = $props();

let releaseWaiters: Array<() => void> = [];

$effect(() => {
  if (holdMount) return;
  const waiters = releaseWaiters;
  releaseWaiters = [];
  for (const release of waiters) release();
});

function mountReleased(): Promise<void> {
  if (!holdMount) return Promise.resolve();
  return new Promise((resolve) => releaseWaiters.push(resolve));
}

let container = $state<HTMLElement | null>(null);
let hostMounted = $state(false);
// Native mounts start hidden. Only this attachment can reveal its child once its own bounds are installed.
const visibility = createWebviewVisibility(
  syncBounds,
  (reveal) => project.setPluginWebviewVisible(pluginId, instanceId, reveal),
  (message) => (error = message),
);
$effect(() => {
  if (hostMounted) visibility.update(visible);
});
let resizeFrame: number | null = null;
// Rounded bounds last sent to the host, so a re-sync that finds nothing moved skips the IPC call.
let lastBoundsKey: string | null = null;
let error = $state("");

function currentBounds() {
  const rect = container?.getBoundingClientRect();
  if (!rect) return null;
  return {
    x: Math.max(0, rect.left),
    y: Math.max(0, rect.top),
    width: Math.max(1, rect.width),
    height: Math.max(1, rect.height),
    viewportWidth: Math.max(1, window.innerWidth),
    viewportHeight: Math.max(1, window.innerHeight),
  };
}

function boundsKey(bounds: NonNullable<ReturnType<typeof currentBounds>>) {
  return [bounds.x, bounds.y, bounds.width, bounds.height, bounds.viewportWidth, bounds.viewportHeight]
    .map((value) => Math.round(value))
    .join(",");
}

function scheduleResize() {
  if (!hostMounted || resizeFrame !== null) return;
  resizeFrame = window.requestAnimationFrame(() => {
    resizeFrame = null;
    visibility.resize();
  });
}

async function syncBounds() {
  const bounds = currentBounds();
  if (!bounds) throw new Error("sandbox view container is unavailable");
  const key = boundsKey(bounds);
  if (key === lastBoundsKey) return;
  // A partial native failure may already have moved the child.
  lastBoundsKey = null;
  await project.resizePluginWebview(pluginId, instanceId, bounds);
  lastBoundsKey = key;
}

/**
 * The container moves when anything above it changes size, not only when it resizes itself.
 * Observe the container, each ancestor up to document.body, and the preceding siblings of both.
 */
function observePositionSources(observer: ResizeObserver) {
  for (let node: HTMLElement | null = container; node && node !== document.body; node = node.parentElement) {
    observer.observe(node);
    for (let sibling = node.previousElementSibling; sibling; sibling = sibling.previousElementSibling)
      observer.observe(sibling);
  }
}

onMount(() => {
  // Captured for teardown. A `{#key}` swap creates the next view before this
  // cleanup runs. Closing every webview of this plugin would close that newer instance.
  const mountedPluginId = pluginId;
  const mountedInstanceId = instanceId;
  const isPooled = pooled;
  let alive = true;
  let submitted = false;
  const observer = new ResizeObserver(scheduleResize);
  observePositionSources(observer);
  window.addEventListener("resize", scheduleResize);
  window.visualViewport?.addEventListener("resize", scheduleResize);
  // Scroll events do not bubble, so the capture listener on window sees scrolling in any ancestor.
  window.addEventListener("scroll", scheduleResize, { capture: true, passive: true });
  // Fonts that finish loading after mount can change the height of the content above the container.
  void document.fonts?.ready.then(() => {
    if (alive) scheduleResize();
  });

  const mount = async () => {
    // WebKit can pause frames while the window is hidden. Measure after the DOM
    // flush and navigation release. The visibility controller rechecks before reveal.
    await tick();
    while (alive && !submitted) {
      await mountReleased();
      await runWebviewOperation(async () => {
        if (!alive || holdMount) return;
        lastBoundsKey = null;
        // With reuse=false the native mount itself replaces the previous document.
        const bounds = currentBounds();
        if (!bounds) throw new Error($ui("sandbox view container is unavailable"));
        const serialisedState = moduleState ? JSON.stringify(moduleState) : undefined;
        const self = { pluginId: mountedPluginId, instanceId: mountedInstanceId };
        const mountKey = webviewMountKey(mountedPluginId, {
          viewId,
          mapEntityId,
          linkId,
          entityId,
          moduleState: serialisedState,
        });
        // A pooled view keeps its own webview when the host still has one with these params. The host closes every
        // embedded webview that is not in `retain`.
        const plan = prepareMount?.(self, mountKey);
        const reuse = isPooled && (plan?.reuse ?? false);
        const keep = plan?.retain ?? (isPooled ? [self] : []);
        submitted = true;
        const outcome = await mountWithPlan(plan, () =>
          project.mountPluginWebview(
            mountedPluginId,
            mountedInstanceId,
            viewId,
            bounds,
            mapEntityId,
            linkId,
            entityId,
            serialisedState,
            reuse,
            keep,
          ),
        );
        if (!alive) return;
        hostMounted = true;
        lastBoundsKey = boundsKey(bounds);
        scheduleResize();
        if (isPooled) onmounted?.(outcome, self, mountKey);
      });
    }
  };
  void mount().catch((cause) => {
    if (alive) error = cause instanceof Error ? cause.message : String(cause);
  });

  return () => {
    alive = false;
    for (const release of releaseWaiters.splice(0)) release();
    hostMounted = false;
    visibility.dispose();
    observer.disconnect();
    window.removeEventListener("resize", scheduleResize);
    window.visualViewport?.removeEventListener("resize", scheduleResize);
    window.removeEventListener("scroll", scheduleResize, { capture: true });
    if (resizeFrame !== null) window.cancelAnimationFrame(resizeFrame);
    // A pooled instance stays alive, hidden. The shell unmounts it when its tab closes; this view only suspends,
    // so it cannot bring a closed tab's instance back.
    if (submitted)
      void runWebviewOperation(() =>
        teardownWebview(
          () =>
            isPooled
              ? project.suspendPluginWebview(mountedPluginId, mountedInstanceId)
              : project.unmountPluginWebview(mountedPluginId, mountedInstanceId),
          () => project.setPluginWebviewVisible(mountedPluginId, mountedInstanceId, false),
          () => project.unmountPluginWebview(mountedPluginId, mountedInstanceId),
        ),
      ).catch((cause) => console.error("Could not detach plugin webview", cause));
  };
});
</script>

<section class="sandbox-view-shell" aria-label={title}>
  <div
    bind:this={container}
    class="sandbox-view-container"
    data-plugin-id={pluginId}
    data-instance-id={instanceId}
    aria-busy={!hostMounted}>
    {#if error}<p class="sandbox-view-error">{$nativeErrorText(error)}</p>{:else if !hostMounted}<p
        class="sandbox-view-loading">
        {$ui("Loading plugin view…")}
      </p>{/if}
  </div>
</section>

<style>
.sandbox-view-shell {
  display: flex;
  min-height: 0;
  height: auto;
  flex: 1 1 auto;
  flex-direction: column;
}
.sandbox-view-container {
  position: relative;
  min-height: 0;
  flex: 1;
  background: var(--surface);
}
.sandbox-view-loading,
.sandbox-view-error {
  margin: 24px 40px;
  color: var(--ink-soft);
  font-size: 12px;
}
.sandbox-view-error {
  color: var(--danger);
}
@media (max-width: 760px) {
  .sandbox-view-loading,
  .sandbox-view-error {
    margin: 20px 17px;
  }
}
</style>
