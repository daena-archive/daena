import assert from "node:assert/strict";
import { stripTypeScriptTypes } from "node:module";
import vm from "node:vm";
import { historyShortcutForKey } from "../packages/modules/history-shortcuts.ts";
import {
  DEFAULT_LANGUAGE_PANE,
  LANGUAGE_STATE_EVENT_TYPE,
  createLanguageStatePublisher,
  isLanguagePane,
  paneStatePayload,
  parseLanguageHostMessage,
  parseLanguageMountParams,
  pickLanguageManifest,
} from "../packages/modules/language/src/plugin-protocol.ts";
import { createBrokerEditorHost, SHARED_ASSET_READ_METHOD } from "../src/lib/editor/broker-host.ts";
import fs from "node:fs";

// An empty submission uses the same visible, described error for keyboard and pointer.
const lexiconForm = fs.readFileSync("packages/modules/language/src/panes/Lexicon.svelte", "utf8");
const lemmaField = lexiconForm.split('name="lemma"')[1].split("</label>")[0];
assert.match(lemmaField, /required/);
assert.match(lemmaField, /aria-describedby=\{error === missingLemma \? lemmaErrorId/);
assert.match(lemmaField, /id=\{lemmaErrorId\}[^>]+role="alert"[^>]*>.*Lemma is required/);
assert.match(lexiconForm, /if \(error === missingLemma && draft.lemma.trim\(\)\) error = ""/);

// Sticky grid headers must stay below the surrounding sticky action bar.
assert.match(
  fs.readFileSync("packages/modules/language/src/editor/parts/ParadigmGrid.svelte", "utf8"),
  /\.grammar-paradigm\s*\{[^}]*isolation: isolate/,
);

// The webview raises the SDK's 256 KiB response limit, so large lexicons and long documents load.
assert.match(
  fs.readFileSync("packages/modules/language/src/plugin-main.ts", "utf8"),
  /createBrowserPluginRpcTransport\(\{ maxResponseBytes: LANGUAGE_RPC_MAX_RESPONSE_BYTES \}\)/,
);

// Mount parameters: entityId and the percent-encoded pane state from SandboxView.
const launch = parseLanguageMountParams(
  "?project=p&view=language-workspace&entityId=e-1&state=%7B%22pane%22%3A%22grammar%22%7D",
);
assert.equal(launch.projectId, "p");
assert.equal(launch.entityId, "e-1");
assert.equal(launch.pane, "grammar");
assert.deepEqual(launch.moduleState, { pane: "grammar" });

const bare = parseLanguageMountParams("?project=p");
assert.equal(bare.entityId, null, "no selection means no entity");
assert.equal(bare.pane, DEFAULT_LANGUAGE_PANE);
assert.equal(bare.moduleState, null);

const unknownPane = parseLanguageMountParams("?state=%7B%22pane%22%3A%22nope%22%7D&entityId=");
assert.equal(unknownPane.pane, "overview", "unknown panes fall back to Overview");
assert.equal(unknownPane.entityId, null, "an empty entityId counts as none");

for (const broken of ["?state=%7Bnot-json", "?state=%5B1%5D", "?state=%22text%22"]) {
  const parsed = parseLanguageMountParams(broken);
  assert.equal(parsed.moduleState, null, `${broken} is ignored`);
  assert.equal(parsed.pane, "overview");
}

for (const pane of ["overview", "lexicon", "sounds", "writing", "grammar", "forms", "samples"]) {
  assert.equal(isLanguagePane(pane), true, pane);
}
assert.equal(isLanguagePane("guides"), false);
assert.equal(isLanguagePane(undefined), false);

// The pane tab's key handler runs before the webview's bubbling history listener.
{
  const workspace = fs.readFileSync("packages/modules/language/src/LanguageWorkspace.svelte", "utf8");
  const handler = workspace.match(/function roveTabs\([\s\S]*?\n\}/)[0];
  const clicks = [];
  const buttons = [0, 1, 2].map((i) => ({ focus() {}, click: () => clicks.push(i) }));
  const context = { paneListEl: { querySelectorAll: () => buttons } };
  vm.runInNewContext(stripTypeScriptTypes(handler), context);
  const press = (key, altKey) => {
    const event = {
      key,
      altKey,
      defaultPrevented: false,
      preventDefault() {
        this.defaultPrevented = true;
      },
    };
    context.roveTabs(event, 0);
    return historyShortcutForKey(event);
  };
  assert.equal(press("ArrowLeft", true), "history-back");
  assert.equal(press("ArrowRight", true), "history-forward");
  assert.deepEqual(clicks, []);
  for (const key of ["ArrowLeft", "ArrowRight", "Home", "End"]) assert.equal(press(key, false), null);
  assert.deepEqual(clicks, [2, 1, 0, 2]);
}

// Final checks are silent only for an explicit flag.
const finalCheck = { type: "language.can-leave", requestId: "r-final", finalCheck: true };
assert.deepEqual(parseLanguageHostMessage(finalCheck), finalCheck);
assert.equal(parseLanguageHostMessage({ ...finalCheck, finalCheck: "yes" }).finalCheck, undefined);

assert.deepEqual(parseLanguageHostMessage({ type: "language.pane", pane: "sounds" }), {
  type: "language.pane",
  pane: "sounds",
});
assert.deepEqual(parseLanguageHostMessage({ type: "language.can-leave", requestId: "r-1" }), {
  type: "language.can-leave",
  requestId: "r-1",
});
assert.equal(parseLanguageHostMessage({ type: "language.pane", pane: "bogus" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.can-leave", requestId: "" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.can-leave" }), null);
assert.equal(parseLanguageHostMessage({ type: "other.message", pane: "overview" }), null);
assert.equal(parseLanguageHostMessage("language.pane"), null);
assert.equal(parseLanguageHostMessage(null), null);

// language.resume carries the language and the pane, and nothing else is accepted in their place.
assert.deepEqual(parseLanguageHostMessage({ type: "language.resume", entityId: "e-1", pane: "lexicon" }), {
  type: "language.resume",
  entityId: "e-1",
  pane: "lexicon",
});
assert.equal(parseLanguageHostMessage({ type: "language.resume", entityId: "", pane: "lexicon" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.resume", entityId: "e-1", pane: "bogus" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.resume", entityId: "e-1" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.resume", entityId: 7, pane: "overview" }), null);
assert.equal(parseLanguageHostMessage({ type: "language.resume", entityId: "x".repeat(129), pane: "overview" }), null);

// The webview handles it: the bridge subscribes, the workspace shows the pane, then reads the language again,
// which makes the active pane load; Overview skips a reload for an unchanged language, so it has a refresh token.
{
  const main = fs.readFileSync("packages/modules/language/src/plugin-main.ts", "utf8");
  assert.match(
    main,
    /onResume: \(handler\) =>[\s\S]*?parsed\?\.type === "language\.resume"\) handler\(parsed\.entityId, parsed\.pane\)/,
  );
  const workspace = fs.readFileSync("packages/modules/language/src/LanguageWorkspace.svelte", "utf8");
  assert.match(workspace, /bridge\?\.onResume\(\(entityId, next\) => void resumeFromHost\(entityId, next\)\)/);
  assert.match(workspace, /unsubscribeResume\?\.\(\)/, "the subscription is released with the workspace");
  const resume = workspace.slice(
    workspace.indexOf("async function resumeFromHost("),
    workspace.indexOf("async function answerLeaveRequest("),
  );
  assert.match(resume, /resumeCount \+= 1;/);
  assert.match(
    resume,
    /await showHostPane\(next\);\s*await loadLanguage\(entityId\);/,
    "the pane, then the language is read again",
  );
  assert.match(workspace, /refreshToken=\{resumeCount\}/, "Overview is told to read again");
  const overview = fs.readFileSync("packages/modules/language/src/panes/Overview.svelte", "utf8");
  assert.match(overview, /refreshToken = 0/);
  assert.match(overview, /overviewDirty \|\| overviewSaving/, "Overview keeps edits made before the resume");
  assert.match(overview, /loadOverview\(\{ quiet: true \}\)/);
  // Every other pane reloads when the language object is replaced, which loadLanguage does.
  for (const pane of ["Lexicon", "Sounds", "Writing", "Grammar", "Forms", "Samples"]) {
    const source = fs.readFileSync(`packages/modules/language/src/panes/${pane}.svelte`, "utf8");
    assert.match(
      source,
      /if \(languageId === lastLoadedLanguage\) \{\s*untrack\(\(\) => void load\w+\(\)\);\s*return;/,
      `${pane} reloads for an unchanged language id`,
    );
  }
}

// Pane reports derive from the workspace's module state.
assert.deepEqual(paneStatePayload({ pane: "lexicon" }), { kind: "pane", pane: "lexicon" });
assert.equal(paneStatePayload({ pane: "nope" }), null);
assert.equal(paneStatePayload(null), null);

// Publishing: one event type, payload passed through unchanged.
{
  const calls = [];
  const publish = createLanguageStatePublisher({
    async call(method, payload) {
      calls.push({ method, payload });
      return null;
    },
  });
  await publish({ kind: "leave-reply", requestId: "r-2", allowed: false });
  await publish({ kind: "entity-changed", entityId: "e-1", deleted: true });
  assert.deepEqual(calls, [
    {
      method: "event.publish",
      payload: {
        type: LANGUAGE_STATE_EVENT_TYPE,
        payload: { kind: "leave-reply", requestId: "r-2", allowed: false },
      },
    },
    {
      method: "event.publish",
      payload: {
        type: "daena.language/state@1",
        payload: { kind: "entity-changed", entityId: "e-1", deleted: true },
      },
    },
  ]);
}

// A failed publish is reported, never thrown into the edit that triggered it.
{
  const errors = [];
  const publish = createLanguageStatePublisher(
    {
      async call() {
        throw new Error("broker offline");
      },
    },
    (cause) => errors.push(cause),
  );
  await publish({ kind: "open-link", href: "https://example.com" });
  assert.equal(errors.length, 1);
  assert.equal(errors[0].message, "broker offline");
}

// Manifest: the qualified effective manifest wins over the bundled one.
{
  const bundled = { id: "daena.language", schemas: [{ entityTypes: [{ id: "language" }] }] };
  const effective = { id: "daena.language", schemas: [{ entityTypes: [{ id: "daena.language:language" }] }] };
  assert.equal(pickLanguageManifest([{ id: "daena.timeline" }, effective], bundled), effective);
  assert.equal(pickLanguageManifest([{ id: "daena.timeline" }], bundled), bundled);
}

// Editor host: bytes and mime come from the shared-asset begin call, not Tauri.
{
  const calls = [];
  const fetched = [];
  const opened = [];
  const openedEntities = [];
  const bytes = new Uint8Array([1, 2, 3, 4]);
  const host = createBrokerEditorHost({
    rpc: {
      async call(method, payload) {
        calls.push({ method, payload });
        if (method !== SHARED_ASSET_READ_METHOD) throw new Error(`unexpected ${method}`);
        if (payload.path === "assets/missing.png") throw new Error("not project scoped");
        return { handle: "h", url: `/__asset/${payload.path}`, size: 4, mimeType: "image/png" };
      },
    },
    async fetch(url) {
      fetched.push(url);
      return new Response(bytes, { status: 200 });
    },
    openLink: (href) => opened.push(href),
    openEntity: (entityId) => openedEntities.push(entityId),
  });

  assert.equal(typeof host.assets?.pickAndRegisterAsset, "function", "the broker host offers asset management");
  const read = await host.readAssetBytesByPath("assets/a.png");
  assert.deepEqual([...read], [1, 2, 3, 4]);
  assert.deepEqual(fetched, ["/__asset/assets/a.png"]);
  assert.deepEqual(await host.getAssetByPath("assets/a.png"), { mime_type: "image/png" });
  assert.equal(
    calls.filter((call) => call.payload.path === "assets/a.png").length,
    1,
    "metadata reuses the read that already happened",
  );

  assert.equal(await host.readAssetBytesByPath("assets/missing.png"), null, "failed begin resolves to null");
  assert.equal(await host.getAssetByPath("assets/missing.png"), null);

  await host.openExternal("https://example.com/a");
  assert.deepEqual(opened, ["https://example.com/a"]);

  host.openEntity("lang-7");
  assert.deepEqual(openedEntities, ["lang-7"], "the broker host hands entity opens to the shell");
}

{
  const host = createBrokerEditorHost({
    rpc: {
      async call() {
        return { url: "/__asset/x" };
      },
    },
    async fetch() {
      return new Response("nope", { status: 404 });
    },
    openLink() {},
    openEntity() {},
  });
  assert.equal(await host.readAssetBytesByPath("assets/x.png"), null, "non-OK responses resolve to null");
  assert.deepEqual(await host.getAssetByPath("assets/x.png"), { mime_type: undefined });
}

{
  const host = createBrokerEditorHost({
    rpc: {
      async call() {
        throw new Error("transport down");
      },
    },
    async fetch() {
      throw new Error("never reached");
    },
    openLink() {},
    openEntity() {},
  });
  assert.equal(await host.readAssetBytesByPath("assets/x.png"), null);
  assert.equal(await host.getAssetByPath("assets/x.png"), null);
}

console.log("language plugin source tests passed");
