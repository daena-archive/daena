import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";

// Source checks for the keep-alive pool (docs/plans/keep-alive-webviews.md, slices 3 and 4): Writing and Language are
// the pooled views, the pooled and unpooled SandboxView paths stay apart, and the shell wires the pool the way the
// design needs.

const root = resolve(import.meta.dirname, "..");
const read = (path) => readFile(resolve(root, path), "utf8");

const between = (source, start, end) => {
  const from = source.indexOf(start);
  assert.notEqual(from, -1, `source contains ${start}`);
  const to = source.indexOf(end, from + start.length);
  assert.notEqual(to, -1, `source contains ${end} after ${start}`);
  return source.slice(from, to);
};

const page = await read("src/routes/+page.svelte");
const locationView = await read("src/lib/location/LocationView.svelte");
const store = await read("src/lib/location/location-store.svelte.ts");
const sandbox = await read("src/lib/plugins/SandboxView.svelte");
const client = await read("src/lib/project/client.ts");
const lib = await read("src-tauri/src/lib.rs");
const webview = await read("src-tauri/src/plugin_webview.rs");

// Every SandboxView in the shell; only the Writing and Language ones are pooled.
assert.doesNotMatch(page, /<SandboxView\b/);
const usages = [...locationView.matchAll(/<SandboxView\b[\s\S]*?\/>/g)].map((match) => match[0]);
assert.equal(usages.length, 4, "the shell has four SandboxView usages");
const pooled = usages.filter((usage) => /\bpooled\b/.test(usage));
assert.equal(pooled.length, 2, "exactly two SandboxViews are pooled");
const pooledWriting = pooled.find((usage) => /pluginId="daena\.writing"/.test(usage));
const pooledLanguage = pooled.find((usage) => /pluginId="daena\.language"/.test(usage));
assert.ok(pooledWriting && pooledLanguage, "the pooled SandboxViews are the Writing and Language ones");
assert.match(
  pooledWriting,
  /prepareMount=\{webviews\.beginPooledWritingMount\}/,
  "Writing's retain list and reuse come from the pool",
);
assert.match(pooledWriting, /onmounted=\{webviews\.writingMounted\}/, "Writing's mount outcome reaches the shell");
assert.match(
  pooledLanguage,
  /prepareMount=\{webviews\.beginPooledLanguageMount\}/,
  "Language's retain list and reuse come from the pool",
);
assert.match(pooledLanguage, /onmounted=\{webviews\.languageMounted\}/, "Language's mount outcome reaches the shell");
assert.match(
  pooledLanguage,
  /moduleState=\{webviews\.languageMountState\(shownWebviewInstance\)\}/,
  "Language's mount state does not follow the pane the user moved to",
);
for (const usage of usages.filter((candidate) => !/\bpooled\b/.test(candidate))) {
  assert.doesNotMatch(usage, /\bonmounted=/, "an unpooled SandboxView takes no mount outcome");
  // Unpooled embedded views retain the pooled instances that fit beside them, or visiting Lore would close every
  // hidden Writing webview.
  assert.match(
    usage,
    /prepareMount=\{webviews\.prepareUnpooledMount\}/,
    "an unpooled SandboxView keeps the pool alive",
  );
}
const sandboxViews = usages.filter((usage) => /pluginId=\{/.test(usage));
assert.equal(sandboxViews.length, 2, "the graph, Chronology and sandbox views use the two plugin-id-driven usages");
for (const usage of sandboxViews)
  assert.doesNotMatch(usage, /\bpooled\b/, "graph, Chronology and sandbox views are not pooled");

// SandboxView: unpooled behaves as before; pooled adopts and suspends.
assert.match(sandbox, /pooled = false/, "pooled defaults to false");
const mount = between(sandbox, "const mount = async () => {", "void mount().catch");
assert.match(mount, /await runWebviewOperation/);
assert.ok(mount.indexOf("if (!alive || holdMount)") < mount.indexOf("prepareMount?.("));
assert.match(mount, /const reuse = isPooled && \(plan\?\.reuse \?\? false\);/, "only a pooled mount can ask for reuse");
assert.match(
  mount,
  /const keep = plan\?\.retain \?\? \(isPooled \? \[self\] : \[\]\);/,
  "without a plan, a pooled mount keeps itself and an unpooled one keeps nothing",
);
assert.match(mount, /serialisedState,\s*reuse,\s*keep,/, "reuse and the kept list reach the host");
const begin = between(page, "function beginPooledMount(", "\n}\n");
assert.match(
  begin,
  /const known = Boolean\(before && before\.mountKey === mountKey\);[\s\S]*reuse: known/,
  "reuse only for an instance the pool already knew with the same mount key",
);
assert.match(page, /beginPooledWritingMount: beginPooledMount/);
assert.match(between(page, "function beginPooledLanguageMount(", "\n}\n"), /beginPooledMount\(self, mountKey\)/);
const unpooled = between(page, "function prepareUnpooledMount(", "\n}\n");
for (const body of [begin, unpooled]) assert.match(body, /retain: retainForMount\(self\)/);
const plan = between(page, "function retainForMount(", "\n}\n");
assert.match(plan, /retainSet\(webviewPool, \[self, \.\.\.shownWebviews\]\)/);
assert.match(plan, /removeWebviews\(webviewPool, dropped\)/);
assert.match(plan, /languageCreatedState.delete/);
assert.match(unpooled, /reuse: false/);
assert.match(
  mount,
  /if \(isPooled\) onmounted\?\.\(outcome, self, mountKey\)/,
  "only a pooled view reports the outcome",
);
assert.match(mount, /await mountWithPlan\(plan,[\s\S]*?if \(!alive\) return;/);
assert.match(begin, /restoreReady\(\)[\s\S]*known && before\?\.ready[\s\S]*markReady\(webviewPool, self, true\)/);
const teardown = sandbox.slice(sandbox.lastIndexOf("return () => {"), sandbox.indexOf("</script>"));
assert.match(
  teardown,
  /runWebviewOperation\([\s\S]*isPooled\s*\? project\.suspendPluginWebview\(mountedPluginId, mountedInstanceId\)\s*: project\.unmountPluginWebview\(mountedPluginId, mountedInstanceId\)/,
);
assert.doesNotMatch(sandbox, /closePluginWebview/, "teardown never closes every instance of the plugin");

// The shell prunes the pool on one effect over the live tab ids, and clears it with the project session.
const prune = between(page, "$effect(() => {\n  // One place covers every way", "const languageRef");
assert.match(prune, /pruneWebviewPoolTabs\(webviewPool, live\)/, "the pool is pruned to the live tab ids");
assert.match(prune, /prunePlugins\(next, enabled\)/, "the pool is pruned to the enabled plugins");
assert.match(
  prune,
  /unmountPluginWebview\(instance\.pluginId, instance\.instanceId\)/,
  "pruned instances are unmounted",
);
assert.match(prune, /\bliveTabIdKey\b/, "the effect depends on the open tab ids");
const reset = between(page, "function resetProjectSessionState() {", "shellNavigationBusy = false");
assert.match(reset, /webviewPool = emptyWebviewPool;/, "a project switch clears the pool");

// Mount readiness alone cannot reveal an editor that still has its previous load token.
assert.match(
  between(page, "function webviewVisibleFor(", "function visibleWebviewOwner("),
  /ref\.pluginId !== WRITING_PLUGIN_ID \|\| \(store\.writingLoadStatus === "sent" && !store\.selectedLoading\)/,
);
assert.match(teardown, /runWebviewOperation\(\(\) =>\s*teardownWebview\(/);

// A pooled label cannot be shown before the new attachment reports its own bounds.
assert.match(
  sandbox,
  /createWebviewVisibility\([\s\S]*project.setPluginWebviewVisible\(pluginId, instanceId, reveal\)[\s\S]*if \(hostMounted\) visibility.update\(visible\)/,
);
assert.match(webview, /state.hidden = true;/);
assert.match(webview, /hidden: true,/);
assert.match(webview, /\.focused\(false\)/);
assert.match(prune, /pruneHidden\(next, previousShown, shown, Date.now\(\)\)/);

// Full screen ends on the instance that reported it, not on whichever tab is current by then.
const fullscreen = between(store, "endWritingFullscreen() {", "\n  }\n");
assert.match(fullscreen, /postWritingMessage\(writingFullscreenMessage\(false\), instance\)/);
assert.match(store, /writingFullscreenInstance = event\.on \? this\.ctx\.shownWebviewInstance : null/);

// A ready report from a hidden instance still reaches the pool, and is read before the parser of the shown path.
const writingState = between(page, 'listen<WebviewStatePayload>("writing-state"', "return () => {");
assert.ok(
  writingState.includes("locations.forWebview(shownWebviews, WRITING_PLUGIN_ID, event.payload)") &&
    writingState.indexOf("if (!store)") < writingState.indexOf("noteHiddenWebviewReady(WRITING_PLUGIN_ID"),
  "a foreign Writing event is noted for the pool, not handled",
);
const languageState = between(page, 'listen<WebviewStatePayload>("language-state"', ".then((cleanup)");
assert.ok(
  languageState.includes("locations.forWebview(shownWebviews, LANGUAGE_PLUGIN_ID, event.payload)") &&
    languageState.indexOf("if (!store)") < languageState.indexOf("noteHiddenWebviewReady(LANGUAGE_PLUGIN_ID") &&
    languageState.indexOf("noteHiddenWebviewReady(LANGUAGE_PLUGIN_ID") <
      languageState.indexOf("parseLanguageStateEvent"),
  "a foreign Language event is noted for the pool, not handled",
);
for (const [state, plugin] of [
  [writingState, "Writing"],
  [languageState, "Language"],
]) {
  assert.ok(state.includes(`handle${plugin}StateEvent(message, event.payload.instanceId ?? null)`));
}
const openEntity = between(page, "openEntityFromWebview: (", "runShellShortcut:");
assert.match(openEntity, /if \(!external\)[\s\S]*!webviewVisibleFor\(store\)/);
assert.match(openEntity, /store !== focusedLocation\(\) \|\| locations.redirectEntry/);
assert.match(page, /if \(external \|\| loc.section === "language"\) \{\s*await loc.selectSearchResult\(target\)/);
// The shown instance's own ready report reaches the pool too, for either plugin.
assert.match(
  between(store, "handleLanguageStateEvent(", 'case "pane":'),
  /markShownWebviewReady\(LANGUAGE_PLUGIN_ID\)/,
  "a shown Language ready report reaches the shell pool",
);
assert.match(
  page,
  /markShownWebviewReady: \(pluginId\) => \{\s*webviewPool = markReady\(webviewPool, \{ pluginId, instanceId: store\.ctx\.shownWebviewInstance \}, true\);/,
  "the pool records the shown instance",
);

// Language: a reused, ready instance is marked ready from the pool and resumed; it does not wait for an event that
// already came. A created or still-loading one reports ready itself.
assert.match(begin, /known && before\?\.ready && findWebviewEntry\(webviewPool, self\)\?\.mountKey === mountKey/);
const languageMountedSource = between(page, "function languageMounted(", "\n}\n");
assert.match(
  languageMountedSource,
  /outcome !== "reused" \|\| !findWebviewEntry\(webviewPool, self\)\?\.ready/,
  "only a ready, reused instance is resumed",
);
assert.match(languageMountedSource, /languageWebview\.ready = true;/);
assert.match(
  languageMountedSource,
  /postLanguageMessage\(languageResumeMessage\(entityId, loc\.languagePane\), self\.instanceId\)/,
  "language.resume carries the selected language and the shell's pane",
);
// The mount generation guard: the old placeholder's cleanup must not clear what the new one set.
const trackLanguage = between(store, "trackLanguageMount = () => {", "\n  };\n");
assert.match(trackLanguage, /generation !== this\.languageMountGeneration\) return;/);
assert.equal(trackLanguage.split("languageWebview.ready = false;").length, 3);
// The pane is not part of a pooled instance's identity, or every pane change would recreate the webview.
const mountState = between(page, "function languageMountState(", "\n}\n");
assert.match(
  mountState,
  /created\.entityId === loc\.selected\?\.id/,
  "a pinned state is used only for the same language",
);
assert.match(
  mountState,
  /findWebviewEntry\(webviewPool, languageRef\(instanceId\)\)/,
  "and only while the pool knows it",
);
assert.match(
  between(page, "function beginPooledLanguageMount(", "\n}\n"),
  /if \(!plan\.reuse\) languageCreatedState\.set\(/,
  "the state a webview is created with is recorded",
);
// Leaving a Language tab still runs the guard first: the switch is refused when the webview says so.
assert.match(
  between(store, "async canLeaveLanguageSection(", "return await decision;"),
  /languageLeave\.begin\(requestId, finalCheck\);\s*const sent = await this\.postLanguageMessage\(\{ type: "language\.can-leave", requestId, finalCheck \}, instanceId\);/,
);

// Full screen does not follow to the next tab: attaching the next Writing instance ends the outgoing one's.
assert.match(between(store, "trackWritingMount = () => {", "return () => {"), /endWritingFullscreen\(\);/);

// Host side: suspend is a registered command, and the mount takes reuse and retain.
assert.match(lib, /plugin_suspend_webview,/, "plugin_suspend_webview is in the invoke handler");
assert.match(client, /invoke<void>\("plugin_suspend_webview", \{ pluginId, instanceId \}\)/);
assert.match(webview, /reuse: bool,\s*retain: Vec<WebviewInstanceRef>,/, "the mount takes reuse and retain");
assert.match(webview, /Result<MountOutcome, String>/, "the mount reports reused or created");
const suspend = between(webview, "pub(super) fn plugin_suspend_webview(", "\n}\n");
assert.match(suspend, /cancel_plugin_webview_ai\(&app, &label\)/, "suspend cancels the label's AI requests");
assert.match(suspend, /hide_embedded_webview/, "suspend hides the webview");
assert.doesNotMatch(suspend, /\.close\(\)/, "suspend never closes");
const hide = between(webview, "fn hide_embedded_webview(", "\n}\n");
assert.match(hide, /if focused \{\s*if let Some\(main\)/);
assert.match(
  page,
  /listen<unknown>\("plugin-webview-focus"[\s\S]*?webviewFocus.handle\(event.payload, shellNavigationBusy\)/,
);
assert.match(page, /if \(!shellNavigationBusy\) untrack\(webviewFocus.resume\)/);
const dismiss = between(page, "const webviewFocus = createWebviewFocusRouter", "});");
for (const reset of [
  "popoverGroup = null",
  "showProjectMenu = false",
  "railMenuOpen = false",
  "statusCenterOpen = false",
])
  assert.ok(dismiss.includes(reset));
assert.match(page, /instanceId === null \|\| focusWebview\(event.payload\)/);
assert.match(
  webview,
  /embedded_labels_to_close\(&existing, &label, &retained\)/,
  "the mount closes only what is not retained",
);

console.log("webview pool source: ok");
