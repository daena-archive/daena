import assert from "node:assert/strict";
import fs from "node:fs";
import module from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { compileModule } from "svelte/compiler";

// Unit tests for the location store (src/lib/location/location-store.svelte.ts): dirty marking, the save queue,
// conflict state, the stale-result guards and the stale-load token. The store is a Svelte runes module, so this
// test compiles it with `compileModule` while Node loads it: a load hook strips the TypeScript types and runs the
// Svelte compiler on every `*.svelte.ts` file, and a resolve hook maps `$lib/...` and extension-less imports.
// The store is built with a fake LocationContext, so nothing here touches Tauri.

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

function probe(base) {
  for (const candidate of [base, `${base}.ts`, `${base}.js`, path.join(base, "index.ts")]) {
    if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) return candidate;
  }
  return null;
}

module.registerHooks({
  resolve(specifier, context, nextResolve) {
    let base = null;
    if (specifier.startsWith("$lib/")) base = path.join(root, "src/lib", specifier.slice("$lib/".length));
    else if ((specifier.startsWith("./") || specifier.startsWith("../")) && context.parentURL?.startsWith("file:")) {
      base = path.resolve(path.dirname(fileURLToPath(context.parentURL)), specifier);
    }
    if (base) {
      const found = probe(base);
      if (found) return { url: pathToFileURL(found).href, shortCircuit: true };
    }
    // `svelte` itself resolves to the server build under plain Node, whose `tick` and `flushSync` do nothing. The
    // store's compiled code uses the client runtime, so load the client entry (the `browser` condition) to share it.
    if (specifier === "svelte" || specifier === "svelte/reactivity") {
      return nextResolve(specifier, { ...context, conditions: [...context.conditions, "browser"] });
    }
    return nextResolve(specifier, context);
  },
  load(url, context, nextLoad) {
    if (url.startsWith("file:") && url.endsWith(".svelte.ts") && !url.includes("/node_modules/")) {
      const source = fs.readFileSync(fileURLToPath(url), "utf8");
      const js = module.stripTypeScriptTypes(source, { mode: "strip" });
      const { js: compiled } = compileModule(js, { filename: fileURLToPath(url), generate: "client" });
      return { format: "module", source: compiled.code, shortCircuit: true };
    }
    return nextLoad(url, context);
  },
});

// A window whose timers the test fires by hand, so autosave and date-field timers are deterministic.
const timers = new Map();
let nextTimer = 1;
// The store reads and writes the collection query and the pane layout through `localStorage`.
const storage = new Map();
globalThis.localStorage = {
  getItem: (key) => (storage.has(key) ? storage.get(key) : null),
  setItem: (key, value) => void storage.set(key, String(value)),
  removeItem: (key) => void storage.delete(key),
};
globalThis.window = {
  innerWidth: 1400,
  setTimeout(fn, ms) {
    const id = nextTimer++;
    timers.set(id, { fn, ms });
    return id;
  },
  clearTimeout(id) {
    timers.delete(id);
  },
};
const fireTimers = () => {
  const due = [...timers.entries()];
  timers.clear();
  for (const [, timer] of due) timer.fn();
};

const { LocationStore, isRevisionConflict, emptyEntityPage, specializedSurfaceKeyForLocation } =
  await import("../src/lib/location/location-store.svelte.ts");
const { ReactiveContextState } = await import("./location-store-reactive.svelte.ts");
const { houseTreeTabPresentation } = await import("../src/lib/shell/breadcrumbs.ts");
const { flushSync, tick: svelteTick } = await import("svelte");
const {
  collectionPaneDefault,
  collectionPaneMax,
  collectionPaneMin,
  inspectorPaneDefault,
  inspectorPaneMax,
  inspectorPaneMin,
  loadWorkbenchLayout,
  workbenchLayoutStorageKey,
} = await import("../src/lib/shell/workbench-persistence.ts");
/** A snapshot free of Svelte proxies, for deep comparisons. */
const plain = (value) => JSON.parse(JSON.stringify(value));

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
const tick = () => new Promise((resolve) => setImmediate(resolve));

const entity = (id, extra = {}) => ({ id, name: `Entity ${id}`, entity_type: "daena.lore:character", ...extra });
const DEFINITIONS = [
  { key: "title", label: "Title", type: "text" },
  { key: "born", label: "Born", type: "date" },
];

/**
 * A store with a fake context. `project` records every call; individual methods can be replaced per test.
 * `calls` collects the context callbacks the store made, in order.
 */
function createFixture(overrides = {}) {
  if (!overrides.keepStorage) storage.clear();
  const calls = [];
  const record =
    (name) =>
    (...args) => {
      calls.push([name, ...args]);
    };
  // The state the store's effects react to is reactive, so a test can change it like the page does.
  const reactive = new ReactiveContextState();
  const state = {
    entities: [entity("a"), entity("b")],
    projectDiagnostics: [],
    get ready() {
      return reactive.ready;
    },
    set ready(value) {
      reactive.ready = value;
    },
    get projectInfo() {
      return reactive.projectInfo;
    },
    set projectInfo(value) {
      reactive.projectInfo = value;
    },
    get moduleCount() {
      return reactive.moduleCount;
    },
    set moduleCount(value) {
      reactive.moduleCount = value;
    },
    entityTypes: ["daena.lore:character"],
    adminPlugins: null,
    // What the page's helpers answer: collection tabs, enabled sections, the section that owns an entity type.
    collectionTabs: { writing: [], timeline: [] },
    enabledSections: ["lore", "houses", "timeline", "writing", "language", "maps"],
    sectionByType: {},
    loreTypes: ["daena.lore:character"],
    manifests: {},
    collectionEntities: [],
    pluginItems: {},
    storedDocuments: { a: "body a", b: "body b" },
    storedRevision: { a: "r1", b: "r1" },
  };
  const concurrency = { current: 0, max: 0, saves: [] };
  const project = {
    documentBacklinks: async () => [],
    listDocuments: async (id) => [
      { entity_id: id, body: state.storedDocuments[id] ?? "", format: "markdown", revision: state.storedRevision[id] },
    ],
    listFields: async () => [],
    entrySaveReceipt: async () => null,
    listMapLocations: async () => [],
    getEntity: async (id) => state.entities.find((candidate) => candidate.id === id) ?? null,
    saveEntry: async (payload) => {
      concurrency.saves.push(payload);
      state.storedDocuments[payload.document.entity_id] = payload.document.body;
      return {
        document_revision: state.storedRevision[payload.document.entity_id],
        field_revisions: payload.fields.map((field) => "saved-" + field.key),
      };
    },
    saveRecoveryCopy: async (id, body) => `/recovery/${id}.md`,
    postPluginWebviewMessage: async () => true,
    takePluginTextTransfer: async () => "",
    aiCancelText: async () => {},
    aiGenerateText: async () => "request",
    aiPollText: async () => [],
    ...overrides.project,
  };
  const ctx = {
    project,
    get entities() {
      return state.entities;
    },
    get projectDiagnostics() {
      return state.projectDiagnostics;
    },
    calendarDefinitions: {},
    get ready() {
      return state.ready;
    },
    get projectInfo() {
      return state.projectInfo;
    },
    get adminPlugins() {
      return state.adminPlugins;
    },
    get moduleCount() {
      return state.moduleCount;
    },
    workspaceSectionOrder: ["lore", "houses", "timeline", "writing", "language", "maps"],
    sectionEntityTypes: () => state.entityTypes,
    activeTabEntityTypes: () => undefined,
    confirmDialog: async () => true,
    saveDiscardDialog: async () => "save",
    setError: record("setError"),
    resetSelectionShellState: record("resetSelectionShellState"),
    recordShellDeparture: record("recordShellDeparture"),
    redirectEntry: () => false,
    entrySaved: () => {},
    mapLocationSaved: record("mapLocationSaved"),
    closePluginWebview: record("closePluginWebview"),
    dismissSettings: async () => {
      calls.push(["dismissSettings"]);
      store.showSettings = false;
      return true;
    },
    openSettings: async (section) => {
      calls.push(["openSettings", section]);
      store.showSettings = true;
      store.settingsSurface = "application";
      store.settingsSection = section;
    },
    openProjectCenter: async (section) => {
      calls.push(["openProjectCenter", section]);
      store.showSettings = true;
      store.settingsSurface = "project";
      store.projectSection = section;
    },
    clearGlobalQuery: record("clearGlobalQuery"),
    refreshAdmin: async () => {
      calls.push(["refreshAdmin"]);
    },
    pluginNavigationItemByKey: (key) => state.pluginItems[key] ?? null,
    appendEntityToCache: (added) => {
      calls.push(["appendEntityToCache", added.id]);
      state.entities.push(added);
    },
    manifestForWorkspaceSection: (target) => state.manifests[target] ?? null,
    collectionTabsFor: (target) => state.collectionTabs[target] ?? [],
    enabledWorkspaceSections: () => state.enabledSections,
    allEntityTypesForSection: () => new Set(state.loreTypes),
    sectionForEntityType: (entityType) => state.sectionByType[entityType] ?? null,
    collectionResult: () => ({ entities: state.collectionEntities }),
    housesModuleContext: () => ({}),
    mapsNavigationItem: () => null,
    emptyInspectorDefinitions: () => [],
    selectedRelationshipIds: () => [],
    listenAiStream: async () => () => {},
    contextFor: () => ({
      module: { capabilities: [] },
      relationships: { list: async () => [] },
      assets: { list: async () => [] },
    }),
    contextOwningRelationshipType: () => {
      throw new Error("not used");
    },
    activeManifest: () => ({ schemas: [] }),
    activeModuleId: () => "daena.lore",
    definitions: () => DEFINITIONS,
    chronologyDateDefinitions: () => DEFINITIONS.filter((definition) => definition.type === "date"),
    namespaceForField: () => "daena.lore",
    sectionEnabled: () => true,
    mapsEnabled: () => false,
    upsertEntityInCache: record("upsertEntityInCache"),
    refreshAfterEntityMutation: async () => {},
    loadEraContexts: async () => [],
    notifyProfileTimelineChanged: record("notifyProfileTimelineChanged"),
    loadProjectStatus: async () => {},
    shownWebviewInstance: "shown",
    writingWebviewShown: false,
    aiProvider: { name: "" },
    aiPromptTemplates: [],
    markShownWebviewReady: record("markShownWebviewReady"),
    openExternal: record("openExternal"),
    openEntityFromWebview: record("openEntityFromWebview"),
    runShellShortcut: record("runShellShortcut"),
    openEntityEditDialog: record("openEntityEditDialog"),
    confirmWritingArchive: record("confirmWritingArchive"),
    ...overrides.ctx,
  };
  const store = new LocationStore(ctx);
  let restoring = false;
  Object.defineProperty(store, "restoring", {
    get: () => restoring,
    set: (value) => {
      restoring = value;
      calls.push(["restoring", value]);
    },
  });
  // The leave bridges used to be context callbacks. They are store methods now; record them the same way, in front
  // of the real method, so the leave-sequence checks still see the order.
  for (const name of [
    "flushWritingWebview",
    "canLeaveLanguageSection",
    "requestLanguagePane",
    "notifyWritingSaved",
    "resolveDirtyMapSession",
    "closeAiRewrite",
    "closeAiFieldFill",
  ]) {
    const original = store[name].bind(store);
    store[name] = (...args) => {
      calls.push([name, ...args]);
      return original(...args);
    };
  }
  // The section and the Writing tab belong to the store now; tests set them through the state like the page did.
  for (const name of ["section", "writingView"]) {
    Object.defineProperty(state, name, {
      get: () => store[name],
      set: (value) => {
        store[name] = value;
      },
    });
  }
  // The page is mounted before anything else runs, so the first run of the store's effects is already behind it.
  flushSync();
  return { store, ctx, state, calls, project, concurrency };
}

/** Selects "a" and waits for the load, leaving the store clean with no timers armed. */
async function openEntry(fixture, id = "a") {
  await fixture.store.selectEntity(fixture.state.entities.find((candidate) => candidate.id === id));
  assert.equal(fixture.store.selectedLoading, false);
  timers.clear();
}

// A negative population is repairable in old projects, but a new invalid edit must never reach saveEntry.
{
  const population = { key: "population", label: "Population", type: "number" };
  const fixture = createFixture({ ctx: { definitions: () => [population] } });
  fixture.state.entities[0].entity_type = "daena.lore:place";
  await openEntry(fixture);
  const { store, concurrency } = fixture;
  store.fields = { population: -42 };
  assert.match(store.populationProblem, /zero or greater/);
  store.updateDocumentBody("edit the story");
  assert.equal(await store.flushAutoSave(), true);
  assert.equal(concurrency.saves[0].fields.length, 0);
  const edit = (value) => store.updateField(population, { currentTarget: { value } });
  edit("-5");
  assert.match(store.saveValidation.label, /population/);
  assert.equal(store.autoSaveTimer, null);
  assert.equal(await store.flushAutoSave(), false);
  assert.equal(store.saveError, "");
  assert.equal(concurrency.saves.length, 1);
  for (const value of ["0", "42", ""]) {
    edit(value);
    assert.equal(store.saveValidation, null);
    assert.ok(store.autoSaveTimer);
    assert.equal(await store.flushAutoSave(), true);
  }
  assert.equal(concurrency.saves[1].fields[0].value, 0);
  assert.equal(concurrency.saves[2].fields[0].value, 42);
  store.destroy();
}

// A Language mount must never see the manuscript that was active before Quick Open.
for (const enabled of [true, false]) {
  const fixture = createFixture();
  const { state, store, calls } = fixture;
  state.section = "writing";
  state.entities[0].entity_type = "daena.writing:manuscript";
  await openEntry(fixture);
  state.manifests.language = { name: "Languages", schemas: [{ entityTypes: [{ id: "language" }] }] };
  if (!enabled) state.enabledSections = ["lore", "writing", "houses"];
  const duringMount = [];
  const flush = store.flushAutoSave;
  store.flushAutoSave = async () => {
    if (store.section === "language") duringMount.push(store.selected?.id);
    return flush();
  };
  const load = store.loadSelectedState.bind(store);
  store.loadSelectedState = async (entity) => {
    if (store.section === "language") duringMount.push(store.selected?.id);
    return load(entity);
  };
  await store.selectSearchResult(entity("b", { entity_type: "language" }));
  if (enabled) {
    assert.deepEqual(duringMount, ["b"]);
    assert.equal(store.selected?.id, "b");
  } else {
    assert.equal(store.section, "writing");
    assert.equal(store.selected?.id, "a");
    assert.match(calls.at(-1)[1], /Enable Languages/);
  }
  store.destroy();
}

// Home and Quick Open must agree on the workspace for a saved map, including in a split.
for (const type of ["daena.maps:canvas", "daena.maps:world-map"]) {
  const { store, state, calls } = createFixture();
  state.ready = true;
  state.projectInfo = { root: "/test" };
  state.manifests.maps = { name: "Maps", schemas: [{ entityTypes: [{ id: type }] }] };
  state.entityTypes = [type];
  const map = entity("b", { entity_type: type });
  state.entities = [map];
  store.projectHomeOpen = true;
  state.enabledSections = ["lore"];
  await store.selectSearchResult(map);
  assert.equal(store.projectHomeOpen, true);
  assert.match(calls.at(-1)[1], /Enable Maps/);
  state.enabledSections = ["lore", "maps"];
  const destination = store.entryTabIdentity(map.id, true);
  await store.selectSearchResult(map);
  await tick();
  assert.equal(store.section, "maps");
  assert.equal(store.selected?.id, map.id);
  assert.equal(store.entryTabIdentity(map.id, false), destination);
  store.destroy();
}

// A cold Home or Quick Open result must win over a previous collection page.
for (const type of ["daena.lore:character", "language"]) {
  const { store, state } = createFixture();
  state.ready = true;
  state.projectInfo = { root: "/test" };
  state.manifests.language = { schemas: [{ entityTypes: [{ id: "language" }] }] };
  state.entityTypes = ["language"];
  state.collectionEntities = [entity("a", { entity_type: type })];
  store.projectHomeOpen = true;
  await store.selectSearchResult(entity("b", { entity_type: "language" }));
  await tick();
  assert.equal(store.section, "language");
  assert.equal(store.selected?.id, "b");
  store.destroy();
}

{
  const fixture = createFixture({
    ctx: { definitions: () => ["startsAt", "endsAt"].map((key) => ({ key, type: "date", label: key })) },
  });
  await openEntry(fixture);
  const { store, concurrency } = fixture;
  store.fields = { ...store.fields, startsAt: "2026-2-28", endsAt: "2026" };
  assert.equal(store.dateRangeValidationError, "");
  store.updateInspectorDateField("endsAt", "2025");
  assert.match(store.dateRangeValidationError, /End date/, "validation precedes the date debounce");
  fireTimers();
  assert.equal(store.autoSaveTimer, null);
  assert.equal(await store.flushAutoSave(), false, "leaving must preserve the invalid draft");
  assert.match(store.dateRangeValidationError, /End date/);
  assert.equal(store.saveError, "");
  assert.equal(store.autoSaveFailureCount, 0);
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(concurrency.saves.length, 0);
  store.updateInspectorDateField("endsAt", "2026");
  assert.equal(store.dateRangeValidationError, "", "correcting the date clears validation immediately");
  fireTimers();
  assert.ok(store.autoSaveTimer, "correction resumes autosave");
  fireTimers();
  await tick();
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(concurrency.saves.length, 1);
  assert.deepEqual(
    concurrency.saves[0].fields.map((field) => [field.key, field.value.year]),
    [["endsAt", 2026]],
  );

  store.updateInspectorDateField("startsAt", "2027");
  assert.equal(await store.saveDocument(), false);
  store.clearDateField("endsAt");
  assert.equal(store.dateRangeValidationError, "");
  assert.equal(await store.saveDocument(), true);

  store.fields = { ...store.fields, startsAt: "2027", endsAt: "2026" };
  assert.equal(store.dateRangeValidationError, "", "untouched legacy dates do not block other edits");
  store.updateDocumentBody("unrelated edit");
  assert.equal(await store.saveDocument(), true);
  store.destroy();
}

{
  const fixture = createFixture({
    project: {
      queryEntities: async (query) => {
        assert.equal(query.archived, true);
        return { items: [entity("hidden", { deleted: true, name: "Mira Vale" })], has_more: false };
      },
    },
  });
  const { store } = fixture;
  store.relationships = [{ source_id: "a", target_id: "hidden", relationship_type: "originates_from" }];
  store.documentBody = "[[]](gone)";
  flushSync();
  await tick();
  assert.deepEqual(
    store.archivedReferences.map((entry) => entry.name),
    ["Mira Vale"],
  );
  store.relationships = [];
  store.documentBody = "[[]](hidden) and [[]](gone)";
  flushSync();
  await tick();
  assert.equal(store.archivedReferences[0]?.name, "Mira Vale");
  assert.equal(
    fixture.state.entities.some((entry) => entry.deleted),
    false,
  );
  store.destroy();
}

// The inspector and its refresh path must agree about imported attachments.
{
  const capabilities = ["asset.read:self"];
  const asset = (id, namespace, entity_id = "a", role = "attachment") => ({ id, namespace, entity_id, role });
  const files = [
    asset("own", "writing"),
    asset("legacy", "daena.core"),
    asset("foreign", "other"),
    asset("different-entry", "daena.core", "b"),
    asset("other-role", "daena.core", "a", "profile"),
  ];
  const fixture = createFixture({
    ctx: {
      activeManifest: () => ({ schemas: [{ namespace: "writing", entityTypes: [] }] }),
      contextFor: () => ({ module: { capabilities } }),
    },
    project: { listAssets: async () => files },
  });
  const { store } = fixture;
  await openEntry(fixture);
  assert.deepEqual(
    plain(store.assets).map((a) => a.id),
    ["own", "legacy"],
  );
  await store.refreshSelectedAssets();
  assert.deepEqual(
    plain(store.assets).map((a) => a.id),
    ["own", "legacy"],
  );
  capabilities.pop();
  await store.refreshSelectedAssets();
  assert.deepEqual(plain(store.assets), []);
  store.destroy();
}

// ---- Class shape: what is reactive and what is a plain field --------------------------------------------------
{
  const { store } = createFixture();
  // The same names the page had as plain `let`s must stay plain: assigning them must not need a reactive scope, and
  // the store must not wrap them. A Set stays a plain Set (a $state Set would be a proxy).
  assert.ok(store.dirtyFieldKeys instanceof Set);
  assert.equal(store.selectedLoadToken, 0);
  assert.equal(store.documentRevision, 0);
  assert.equal(store.saveInFlight, null);
  assert.equal(store.saveQueued, false);
  assert.equal(store.autoSaveTimer, null);
  assert.equal(store.documentMode, "edit");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(typeof store.destroy, "function");
  store.destroy();
}

// ---- Dirty marking --------------------------------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  await openEntry(fixture);
  assert.equal(store.selected.id, "a");
  assert.equal(store.documentBody, "body a");
  assert.equal(store.loadedDocumentRevision, "r1");
  assert.equal(store.hasUnsavedChanges, false);

  store.savedAt = "10:00";
  store.autoSaveFailureCount = 3;
  store.markEntryDirty({ fieldKey: "title" });
  assert.equal(store.documentRevision, 1, "each edit bumps the local edit generation");
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(store.savedAt, "", "an edit clears the saved stamp");
  assert.equal(store.autoSaveFailureCount, 0, "an edit resets the retry backoff");
  assert.deepEqual([...store.dirtyFieldKeys], ["title"]);
  assert.notEqual(store.autoSaveTimer, null, "an edit arms the autosave timer");
  assert.equal(timers.size, 1);
  assert.equal([...timers.values()][0].ms, 900);

  // A document edit marks the document dirty without adding a field key, and re-arms the one timer.
  store.markEntryDirty({ document: true });
  assert.equal(store.documentRevision, 2);
  assert.deepEqual([...store.dirtyFieldKeys], ["title"]);
  assert.equal(timers.size, 1, "re-arming replaces the timer, there is only ever one");

  store.clearDirtyTracking();
  assert.equal(store.dirtyFieldKeys.size, 0);

  // Ignore callbacks from the previous selection while loading.
  store.cancelAutoSave();
  store.hasUnsavedChanges = false;
  store.documentRevision = 0;
  store.selectedLoading = true;
  store.updateDocumentBody("typed during load");
  assert.equal(store.documentBody, "body a");
  assert.equal(store.hasUnsavedChanges, false);
  store.selectedLoading = false;
  store.updateDocumentBody("typed");
  assert.equal(store.documentBody, "typed");
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(store.documentRevision, 1);

  // Autosave is not armed without a selection, with a conflict, or with diagnostics.
  store.cancelAutoSave();
  store.documentConflict = { paths: [], diagnostics: [] };
  store.scheduleAutoSave();
  assert.equal(store.autoSaveTimer, null, "no autosave while a conflict is open");
  store.documentConflict = null;
  fixture.state.projectDiagnostics = ["x"];
  store.scheduleAutoSave();
  assert.equal(store.autoSaveTimer, null, "no autosave while the project has diagnostics");
  fixture.state.projectDiagnostics = [];
  store.cancelAutoSave();
  store.destroy();
}

// A saved ISO first day must survive hydration and unrelated document saves.
for (const [value, expected] of [
  ["0001-01-01", "0001-01-01"],
  ["1-1-1", ""],
  ["1", "1"],
  ["-1-1-1", "-1-1-1"],
]) {
  const fixture = createFixture();
  const { store, project, concurrency } = fixture;
  project.listFields = async () => [{ namespace: "daena.lore", key: "born", value, revision: "v1" }];
  await openEntry(fixture);
  assert.equal(store.fields.born, expected);
  store.updateDocumentBody("Unrelated edit");
  assert.equal(await store.flushAutoSave(), true);
  assert.ok(!concurrency.saves[0].fields.some((field) => field.key === "born"));
  store.destroy();
}

// ---- Date field timers: debounced dirty marking, flushed on demand --------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  await openEntry(fixture);
  store.updateInspectorDateField("born", "1200-01-01");
  assert.equal(store.fields.born, "1200-01-01");
  assert.equal(store.hasUnsavedChanges, false, "the dirty mark is debounced");
  assert.equal(Object.keys(store.dateFieldDirtyTimers).length, 1);
  store.flushDateFieldDirty();
  assert.equal(store.hasUnsavedChanges, true, "flushing applies the pending date edit now");
  assert.deepEqual([...store.dirtyFieldKeys], ["born"]);
  assert.equal(Object.keys(store.dateFieldDirtyTimers).length, 0);
  store.cancelAutoSave();
  store.destroy();
}

// ---- selectEntity: same-id early return -----------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store, calls } = fixture;
  await openEntry(fixture);
  const listCalls = [];
  const original = fixture.project.listDocuments;
  fixture.project.listDocuments = async (id) => {
    listCalls.push(id);
    return original(id);
  };
  calls.length = 0;
  store.markEntryDirty({ document: true });
  store.cancelAutoSave();
  await store.selectEntity(fixture.state.entities[0]);
  assert.deepEqual(calls, [], "selecting the open entry again touches nothing, not even the flush");
  assert.equal(store.hasUnsavedChanges, true, "and does not drop the pending edit");
  assert.deepEqual(listCalls, []);
  assert.equal(fixture.concurrency.saves.length, 0);
  store.clearSelection();
  store.destroy();
}

// ---- selectEntity: flushes and saves first, then switches -----------------------------------------------------
{
  const fixture = createFixture();
  const { store, calls } = fixture;
  await openEntry(fixture);
  store.updateDocumentBody("edited a");
  store.cancelAutoSave();
  calls.length = 0;
  await store.selectEntity(fixture.state.entities[1]);
  assert.equal(fixture.concurrency.saves.length, 1, "the open entry is saved before the switch");
  assert.equal(fixture.concurrency.saves[0].document.entity_id, "a");
  assert.equal(fixture.concurrency.saves[0].document.body, "edited a");
  assert.equal(store.selected.id, "b");
  assert.equal(store.documentBody, "body b");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(store.documentRevision, 0, "a new selection restarts the edit generation");
  assert.deepEqual(
    calls
      .map(([name]) => name)
      .filter((name) => ["flushWritingWebview", "recordShellDeparture", "closeAiRewrite"].includes(name)),
    ["flushWritingWebview", "recordShellDeparture", "closeAiRewrite"],
    "the Writing flush comes first, then history, then the AI dialogs close during the load",
  );
  assert.deepEqual(
    calls.find(([name]) => name === "setError"),
    ["setError", ""],
    "selecting clears the shell error",
  );
  store.destroy();
}

// ---- selectEntity: a failed save blocks the switch ------------------------------------------------------------
{
  const fixture = createFixture({
    project: {
      saveEntry: async () => {
        throw new Error("disk full");
      },
    },
  });
  const { store } = fixture;
  await openEntry(fixture);
  store.updateDocumentBody("edited a");
  store.cancelAutoSave();
  await store.selectEntity(fixture.state.entities[1]);
  assert.equal(store.selected.id, "a", "the selection stays when the save fails");
  assert.equal(store.saveError, "disk full");
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(store.autoSaveFailureCount, 1);
  assert.equal([...timers.values()][0].ms, 2000, "a failed save retries after the first backoff step");
  timers.clear();
  store.destroy();
}

// A rail return resumes the live event without changing explicit history or reopening an archive.
{
  const fixture = createFixture();
  const { state, store } = fixture;
  const type = "daena.timeline:event";
  state.entities[0].entity_type = type;
  state.sectionByType[type] = "timeline";
  state.collectionTabs.timeline = [{ id: "events", entityTypes: [type] }];
  await store.switchSection("timeline", true);
  await openEntry(fixture);
  await store.switchSection("houses", true);
  assert.equal(store.selected, null);
  await store.switchSection("timeline", true);
  assert.equal(store.selected?.id, "a");
  assert.equal(store.documentBody, "body a");
  await store.switchSection("houses", true);
  await store.switchSection("timeline");
  assert.equal(store.selected, null);
  await openEntry(fixture);
  await store.switchSection("houses", true);
  state.entities[0].deleted = true;
  await store.switchSection("timeline", true);
  assert.equal(store.selected, null);
  store.destroy();
}

{
  const fixture = createFixture();
  const { state, store, project } = fixture;
  const slow = deferred();
  state.ready = true;
  state.projectInfo = { root: "/test" };
  store.projectHomeOpen = false;
  store.fieldsDialogOpen = true;
  project.documentBacklinks = async (id) => (id === "a" ? slow.promise : [entity("article")]);
  await openEntry(fixture);
  await openEntry(fixture, "b");
  await tick();
  slow.resolve([entity("stale")]);
  await tick();
  assert.deepEqual(
    store.documentBacklinks.map((item) => item.id),
    ["article"],
  );
  assert.deepEqual(plain(store.relationships), []);
  store.destroy();
}

{
  const fixture = createFixture();
  const { state, store } = fixture;
  state.ready = true;
  state.projectInfo = { root: "/test" };
  store.projectHomeOpen = false;
  state.section = "writing";
  state.entities[0].entity_type = "daena.writing:manuscript";
  state.entities[1].entity_type = "daena.lore:person";
  await openEntry(fixture);
  assert.equal(store.writingSurface, true);
  assert.equal(store.writingEntrySelected, true);
  await openEntry(fixture, "b");
  assert.equal(store.writingSurface, true);
  assert.equal(store.writingEntrySelected, false);
  store.destroy();
}

// ---- Stale loads: selectedLoadToken ---------------------------------------------------------------------------
{
  const slowA = deferred();
  const fixture = createFixture();
  const { store, project } = fixture;
  const original = project.listDocuments;
  project.listDocuments = (id) => (id === "a" ? slowA.promise : original(id));
  const loadA = store.selectEntity(fixture.state.entities[0]);
  await tick();
  assert.equal(store.selected.id, "a");
  assert.equal(store.selectedLoading, true);
  const tokenA = store.selectedLoadToken;
  // Selecting B runs flushAutoSave first (nothing dirty), then B's load, which supersedes A's.
  await store.selectEntity(fixture.state.entities[1]);
  assert.equal(store.selected.id, "b");
  assert.ok(store.selectedLoadToken > tokenA);
  assert.equal(store.documentBody, "body b");
  assert.equal(store.selectedLoading, false);
  slowA.resolve([{ entity_id: "a", body: "STALE BODY A", format: "markdown", revision: "rA" }]);
  await loadA;
  assert.equal(store.documentBody, "body b", "a stale load does not overwrite the current document");
  assert.equal(store.loadedDocumentRevision, "r1", "or the revision");
  assert.equal(store.selectedLoading, false, "or the loading flag");
  store.destroy();
}

// ---- Stale load failure: only the current load reports its error ----------------------------------------------
{
  const failingA = deferred();
  const fixture = createFixture();
  const { store, project, calls } = fixture;
  const original = project.listDocuments;
  project.listDocuments = (id) => (id === "a" ? failingA.promise : original(id));
  const loadA = store.selectEntity(fixture.state.entities[0]);
  await tick();
  await store.selectEntity(fixture.state.entities[1]);
  failingA.reject(new Error("old load failed"));
  await loadA;
  assert.equal(store.selectedLoadError, "", "a stale failure does not mark the new entry as failed");
  assert.equal(store.selected.id, "b");
  // selectEntity reports a failure of the current load through the shell error line.
  const failing = createFixture({
    project: {
      listDocuments: async () => {
        throw new Error("load failed");
      },
    },
  });
  await failing.store.selectEntity(failing.state.entities[0]);
  assert.equal(failing.store.selectedLoadError, "load failed");
  assert.deepEqual(failing.calls.filter(([name]) => name === "setError").at(-1), ["setError", "load failed"]);
  assert.equal(failing.store.selectedLoading, false);
  void calls;
  store.destroy();
  failing.store.destroy();
}

// A slow cache refresh keeps the queue occupied without extending the visible save.
{
  const refresh = deferred();
  const fixture = createFixture();
  await openEntry(fixture);
  const { store, project } = fixture;
  project.getEntity = () => refresh.promise;
  store.updateDocumentBody("committed");
  const save = store.saveDocument();
  await tick();
  assert.ok(store.saveInFlight);
  assert.equal(store.isSaving, false);
  assert.equal(store.hasUnsavedChanges, false);
  assert.ok(store.savedAt);
  store.updateDocumentBody("new draft");
  refresh.resolve(null);
  await save;
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(store.savedAt, "");
  store.destroy();
}

// ---- Save queue: one in flight, one queued --------------------------------------------------------------------
{
  const gates = [deferred(), deferred()];
  let call = 0;
  const fixture = createFixture();
  const { store, project, concurrency } = fixture;
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    const gate = gates[call++];
    concurrency.current += 1;
    concurrency.max = Math.max(concurrency.max, concurrency.current);
    try {
      await gate.promise;
      return await record(payload, options);
    } finally {
      concurrency.current -= 1;
    }
  };
  await openEntry(fixture);

  store.updateDocumentBody("first");
  store.cancelAutoSave();
  const first = store.saveDocument();
  await tick();
  assert.equal(store.isSaving, true);
  assert.notEqual(store.saveInFlight, null, "the first save is in flight");
  assert.equal(call, 1);

  // An edit lands while the save runs, and another save is requested: it queues behind the first.
  store.updateDocumentBody("second");
  store.cancelAutoSave();
  const second = store.saveDocument();
  await tick();
  assert.equal(store.saveQueued, true, "the second request is queued, not started");
  assert.equal(call, 1, "only one saveEntry call exists while the first is in flight");
  // A third request while one is queued still starts nothing new.
  const third = store.saveDocument();
  await tick();
  assert.equal(call, 1);

  gates[0].resolve();
  // The first call does not return until the queued save has run: saveDocument chains it itself.
  await tick();
  await tick();
  assert.equal(call, 2, "the queued save runs after the first completes");
  assert.equal(concurrency.max, 1, "two saves never overlap");
  assert.equal(store.hasUnsavedChanges, true, "the first save does not clear a newer edit");
  gates[1].resolve();
  assert.equal(await first, true);
  assert.equal(await second, true);
  assert.equal(await third, true);
  assert.equal(call, 2, "the third request found nothing left to save");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(store.saveInFlight, null);
  assert.equal(store.saveQueued, false);
  assert.equal(store.isSaving, false);
  assert.deepEqual(
    concurrency.saves.map((payload) => payload.document.body),
    ["first", "second"],
    "each save sends the document as it was when the save started",
  );
  assert.equal(
    fixture.calls.filter(([name]) => name === "notifyWritingSaved").length,
    1,
    "only the clean save is reported to Writing",
  );
  store.destroy();
}

// ---- saveDocument with nothing to save, and flushAutoSave ordering ---------------------------------------------
{
  const fixture = createFixture();
  const { store, calls, concurrency } = fixture;
  await openEntry(fixture);
  calls.length = 0;
  assert.equal(await store.saveDocument(), true);
  assert.equal(concurrency.saves.length, 0, "a clean document is not saved");
  assert.equal(await store.flushAutoSave(), true);
  assert.deepEqual(calls, [["flushWritingWebview"]], "flushAutoSave asks the Writing webview first");

  // The editor is flushed (it may mark the document dirty), then pending date edits, then the timer is cancelled.
  let editorFlushed = 0;
  store.editorRef = {
    insertAiTextAtRequest: () => null,
    replaceAiTextWithMarkdown: () => null,
    flushPendingChanges: () => {
      if (!editorFlushed) {
        editorFlushed += 1;
        store.updateDocumentBody("flushed from the editor");
      }
    },
  };
  assert.equal(await store.flushAutoSave(), true);
  assert.equal(editorFlushed, 1);
  assert.equal(concurrency.saves.length, 1, "text the editor held back is saved by the flush");
  assert.equal(concurrency.saves[0].document.body, "flushed from the editor");
  assert.equal(store.autoSaveTimer, null, "the flush leaves no autosave timer behind");
  assert.equal(store.hasUnsavedChanges, false);
  store.editorRef = null;
  store.destroy();
}

// A completed save only covers the captured generation. Direct navigation must also
// collect edits still inside the editor debounce before replacing the selection.
for (const buffered of [false, true]) {
  const fixture = createFixture();
  const { store, project, state } = fixture;
  await openEntry(fixture);
  const gate = deferred();
  const save = project.saveEntry;
  project.saveEntry = async (...args) => {
    await gate.promise;
    return save(...args);
  };
  store.updateDocumentBody("first edit");
  const switching = store.selectEntity(state.entities[1]);
  await tick();
  assert.ok(store.saveInFlight);
  if (buffered) {
    store.editorRef = {
      flushPendingChanges() {
        store.editorRef = null;
        store.updateDocumentBody("last edit");
      },
    };
  } else store.updateDocumentBody("last edit");
  gate.resolve();
  await switching;
  assert.equal(store.selected.id, "a", "newer input must prevent direct navigation");
  assert.equal(store.documentBody, "last edit");
  assert.ok(store.hasUnsavedChanges);
  await store.selectEntity(state.entities[1]);
  assert.equal(state.storedDocuments.a, "last edit");
  assert.equal(store.selected.id, "b");
  store.destroy();
}

{
  const fixture = createFixture();
  const { store, concurrency } = fixture;
  await openEntry(fixture);
  let now = 0;
  const original = performance.now;
  performance.now = () => now;
  try {
    for (; now < 5000; now += 500) {
      store.updateDocumentBody("edit " + now);
      if (timers.get(store.autoSaveTimer).ms <= 500) {
        fireTimers();
        await tick();
        break;
      }
    }
    assert.equal(concurrency.saves.length, 1, "continuous input has a bounded save delay");
    assert.equal(concurrency.saves[0].document.body, "edit " + now);
    store.updateDocumentBody("new burst");
    assert.equal(timers.get(store.autoSaveTimer).ms, 900);
  } finally {
    performance.now = original;
    store.destroy();
  }
}

{
  const fixture = createFixture();
  const { store, project, state } = fixture;
  await openEntry(fixture);
  const requests = [];
  project.saveEntry = async (input, options) => {
    requests.push(options);
    if (requests.length === 1) throw new Error("lost reply after commit");
    if (requests.length === 2) {
      state.storedRevision.a = "r3";
      state.storedDocuments.a = "other writer";
      return { document_revision: "r2", field_revisions: ["field-r2"] };
    }
    if (options.expectedRevision !== state.storedRevision.a) throw new Error("document revision conflict");
    return { document_revision: "r4", field_revisions: [] };
  };
  store.fields.title = "saved field";
  store.markEntryDirty({ fieldKey: "title" });
  store.updateDocumentBody("my edit");
  assert.equal(await store.flushAutoSave(), false);
  assert.ok(store.hasUnsavedChanges);
  assert.equal(await store.flushAutoSave(), true);
  assert.ok(requests[0].requestId);
  assert.deepEqual(requests[1], requests[0], "unchanged retry reuses the request and revision");
  assert.equal(store.loadedDocumentRevision, "r2", "do not adopt an unseen writer's revision");
  assert.ok(Object.values(store.loadedFieldRevisions).includes("field-r2"));
  store.updateDocumentBody("next edit");
  assert.equal(await store.flushAutoSave(), false);
  assert.notEqual(requests[2].requestId, requests[1].requestId);
  assert.equal(store.conflictDiskBody, "other writer");
  assert.equal(store.documentBody, "next edit");
  store.destroy();
}

// A clear can race the first insert before the field has any persisted revision.
{
  const fixture = createFixture();
  const { store, project, state, concurrency } = fixture;
  await openEntry(fixture);
  const gate = deferred();
  const save = project.saveEntry;
  project.saveEntry = async (...args) => {
    await gate.promise;
    return save(...args);
  };
  store.updateInspectorDateField("born", "1200-01-01");
  const firstTimer = store.dateFieldDirtyTimers.born;
  store.updateInspectorDateField("born", "1200-01-02");
  assert.equal(store.dateFieldDirtyTimers.born, firstTimer, "continuous date input cannot postpone delivery");
  const leaving = store.selectEntity(state.entities[1]);
  await tick();
  assert.ok(store.saveInFlight);
  store.clearDateField("born");
  gate.resolve();
  await leaving;
  assert.equal(store.selected.id, "a");
  assert.ok(store.hasUnsavedChanges);
  await store.selectEntity(state.entities[1]);
  assert.equal(store.selected.id, "b");
  assert.equal(concurrency.saves[1].fields[0].value, "");
  assert.equal(concurrency.saves[1].fields[0].revision, "saved-born");
  store.destroy();
}

// When the draft changes after a lost response, resolve the earlier request
// without replaying it or accepting the revision of an intervening writer.
for (const outcome of ["committed", "rejected", "competitor"]) {
  const fixture = createFixture();
  const { store, project, state } = fixture;
  await openEntry(fixture);
  const requests = [];
  let reads = 0;
  project.entrySaveReceipt = async (id) => {
    assert.equal(id, requests[0].requestId);
    if (++reads === 1) throw new Error("receipt unavailable");
    return outcome === "rejected" ? null : { document_revision: "r2", field_revisions: ["field-r2"] };
  };
  project.saveEntry = async ({ document, fields }, options) => {
    requests.push(options);
    if (requests.length === 1) {
      if (outcome !== "rejected") state.storedRevision.a = "r2";
      throw new Error("reply lost");
    }
    assert.equal(document.body, "new draft");
    assert.equal(fields[0].revision, outcome === "rejected" ? "" : "field-r2");
    if (options.expectedRevision !== state.storedRevision.a) throw new Error("document revision conflict");
    return { document_revision: "r4", field_revisions: ["field-r4"] };
  };
  store.fields.title = "saved field";
  store.markEntryDirty({ fieldKey: "title" });
  store.updateDocumentBody("first");
  assert.equal(await store.flushAutoSave(), false);
  store.updateDocumentBody("new draft");
  assert.equal(await store.flushAutoSave(), false);
  assert.match(store.saveError, /receipt unavailable/);
  assert.equal(requests.length, 1);
  if (outcome === "competitor") state.storedRevision.a = "r3";
  assert.equal(await store.flushAutoSave(), outcome !== "competitor");
  assert.equal(!!store.documentConflict, outcome === "competitor");
  assert.equal(store.documentBody, "new draft");
  assert.equal(requests[1].expectedRevision, outcome === "rejected" ? "r1" : "r2");
  assert.notEqual(requests[1].requestId, requests[0].requestId);
  store.destroy();
}

// An unavailable bridge and a draft typed in Writing while the first save
// was in flight must each prevent a direct selection change.
{
  const fixture = createFixture();
  const { store, project, state } = fixture;
  await openEntry(fixture);
  const detach = store.trackWritingMount();
  store.writingWebview.ready = true;
  store.writingLoad = { entityId: "a", token: "current" };
  project.postPluginWebviewMessage = async () => {
    throw new Error("unavailable");
  };
  await store.selectEntity(state.entities[1]);
  assert.equal(store.selected.id, "a");
  let replies = 0;
  project.postPluginWebviewMessage = async (plugin, instance, message) => {
    if (message.type !== "writing.flush") return;
    store.handleWritingStateEvent({
      kind: "flush-reply",
      requestId: message.requestId,
      draft: { ...store.writingLoad, text: ++replies === 1 ? "first" : "late" },
    });
  };
  await store.selectEntity(state.entities[1]);
  assert.equal(store.selected.id, "a");
  assert.equal(store.documentBody, "late");
  assert.equal(state.storedDocuments.a, "first");
  assert.ok(store.hasUnsavedChanges);
  detach();
  store.destroy();
}

// ---- Stale-result guards in persistDocumentSnapshot -------------------------------------------------------------
{
  // (1) The selection changes while a save runs: nothing of the old entry's result leaks into the new state.
  const gate = deferred();
  const fixture = createFixture();
  const { store, project, calls } = fixture;
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    await gate.promise;
    return await record(payload, options);
  };
  await openEntry(fixture);
  store.updateDocumentBody("edit of a");
  store.cancelAutoSave();
  const saving = store.saveDocument();
  await tick();
  store.clearSelection();
  store.selected = fixture.state.entities[1];
  store.loadedDocumentRevision = "rB";
  calls.length = 0;
  gate.resolve();
  assert.equal(await saving, true, "the save itself still succeeded");
  assert.equal(store.loadedDocumentRevision, "rB", "the revision of the other entry is not overwritten");
  assert.equal(store.savedAt, "", "no saved stamp for an entry that is no longer open");
  assert.equal(
    calls.filter(([name]) => name === "notifyWritingSaved").length,
    0,
    "Writing is not told the new selection was saved",
  );
  store.destroy();
}
{
  // (2) A newer local edit lands during the save: the document stays dirty and the saved stamp is not set.
  const gate = deferred();
  const fixture = createFixture();
  const { store, project, calls } = fixture;
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    await gate.promise;
    return await record(payload, options);
  };
  await openEntry(fixture);
  store.updateDocumentBody("v1");
  store.cancelAutoSave();
  const saving = store.saveDocument();
  await tick();
  const generationAtSave = store.documentRevision;
  store.updateDocumentBody("v2");
  store.cancelAutoSave();
  assert.ok(store.documentRevision > generationAtSave);
  calls.length = 0;
  gate.resolve();
  // The queued path is not taken (no second saveDocument call yet), so the first result settles alone.
  assert.equal(await saving, true);
  assert.equal(store.hasUnsavedChanges, true, "a newer edit keeps the document dirty");
  assert.equal(store.savedAt, "");
  assert.equal(calls.filter(([name]) => name === "notifyWritingSaved").length, 0);
  assert.equal(store.dirtyFieldKeys.size, 0, "the dirty keys are only cleared by a save that covers every edit");
  store.destroy();
}

// ---- Conflicts --------------------------------------------------------------------------------------------------
{
  assert.equal(isRevisionConflict(new Error("Revision conflict on document")), true);
  assert.equal(isRevisionConflict(new Error("disk full")), false);

  let conflict = true;
  const fixture = createFixture();
  const { store, project, state, concurrency } = fixture;
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    if (conflict) throw new Error("revision conflict: the stored revision changed");
    return await record(payload, options);
  };
  await openEntry(fixture);
  state.storedDocuments.a = "body changed on disk";
  state.storedRevision.a = "r2";

  store.updateDocumentBody("my draft");
  store.cancelAutoSave();
  assert.equal(await store.saveDocument(), false);
  assert.deepEqual(store.documentConflict, { paths: [], diagnostics: [] });
  assert.equal(store.conflictDiskBody, "body changed on disk", "the disk body is kept for the conflict view");
  assert.equal(store.saveError, "", "a conflict is not a save error");
  assert.equal(store.savedAt, "");
  assert.equal(store.hasUnsavedChanges, true, "the draft is still unsaved");
  assert.equal(store.autoSaveTimer, null, "no retry is scheduled for a conflict");
  assert.equal(store.autoSaveFailureCount, 0);

  // While the conflict is open, saving and autosave do nothing and the editor is not saved over the disk.
  assert.equal(await store.saveDocument(), false);
  store.markEntryDirty({ document: true });
  assert.equal(store.autoSaveTimer, null);

  // Require a second decision if the version shown in the conflict has changed again.
  state.storedDocuments.a = "newer disk edit";
  await store.overwriteConflict();
  assert.equal(store.conflictDiskBody, "newer disk edit");
  assert.ok(store.documentConflict);
  assert.equal(concurrency.saves.length, 0);
  project.listFields = async () => [
    { namespace: "daena.lore", key: "title", value: "another writer", revision: "unseen" },
  ];
  // Overwrite: take the disk revision, clear the conflict, save the draft on top.
  conflict = false;
  await store.overwriteConflict();
  assert.equal(store.documentConflict, null);
  assert.equal(store.conflictDiskBody, "");
  assert.equal(store.loadedDocumentRevision, "r2", "the draft is saved against the revision now on disk");
  assert.equal(concurrency.saves.at(-1).document.body, "my draft");
  assert.ok(!Object.values(store.loadedFieldRevisions).includes("unseen"));
  assert.equal(store.hasUnsavedChanges, false);
  store.destroy();
}
{
  // Watcher diagnostics arrive between typing and the editor debounce.
  const fixture = createFixture();
  const { store, state, concurrency } = fixture;
  await openEntry(fixture);
  let pending = true;
  store.editorRef = {
    flushPendingChanges() {
      if (pending) store.updateDocumentBody("last keystrokes");
      pending = false;
    },
  };
  state.projectDiagnostics = ["portable files changed"];
  assert.equal(await store.flushAutoSave(), false);
  assert.equal(store.hasUnsavedChanges, true);
  assert.equal(concurrency.saves.length, 0);
  assert.equal(store.autoSaveTimer, null);
  state.projectDiagnostics = []; // The review guard permits a runtime save.
  assert.equal(await store.flushAutoSave(), true);
  assert.equal(state.storedDocuments.a, "last keystrokes");
  assert.equal(concurrency.saves.length, 1);
  store.destroy();
}
{
  // A second inspector change or deletion needs another decision, even
  // when the body never changed.
  const fixture = createFixture();
  const { store, project, concurrency } = fixture;
  let title = { namespace: "daena.lore", key: "title", value: "original", revision: "r1" };
  project.listFields = async () => (title ? [title] : []);
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    if (payload.fields[0].revision !== (title?.revision ?? "")) throw new Error("revision conflict");
    return record(payload, options);
  };
  await openEntry(fixture);
  store.fields.title = "mine";
  store.markEntryDirty({ fieldKey: "title" });
  title = { ...title, value: "theirs", revision: "r2" };
  assert.equal(await store.saveDocument(), false);
  assert.equal(store.conflictPreview.fields[0].revision, "r2");
  title = { ...title, value: "newer", revision: "r3" };
  await store.overwriteConflict();
  assert.equal(store.conflictPreview.fields[0].value, '"newer"');
  assert.equal(store.conflictChanged, true);
  assert.equal(concurrency.saves.length, 0);
  assert.equal(store.hasUnsavedChanges, true);
  title = null;
  await store.overwriteConflict();
  assert.equal(store.conflictPreview.fields[0].value, "(absent)");
  assert.equal(concurrency.saves.length, 0);
  await store.overwriteConflict();
  assert.equal(concurrency.saves[0].fields[0].value, "mine");
  assert.equal(concurrency.saves[0].fields[0].revision, "");
  assert.equal(store.documentConflict, null);
  store.destroy();
}
{
  // Reload discards the draft and takes the disk version.
  let conflict = true;
  const fixture = createFixture();
  const { store, project, state } = fixture;
  const record = project.saveEntry;
  project.saveEntry = async (payload, options) => {
    if (conflict) throw new Error("Revision conflict");
    return await record(payload, options);
  };
  await openEntry(fixture);
  state.storedDocuments.a = "disk version";
  state.storedRevision.a = "r9";
  store.updateDocumentBody("draft");
  store.cancelAutoSave();
  await store.saveDocument();
  assert.notEqual(store.documentConflict, null);
  await store.reloadConflict();
  assert.equal(store.documentConflict, null);
  assert.equal(store.documentBody, "disk version");
  assert.equal(store.loadedDocumentRevision, "r9");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(store.documentRevision, 0);
  assert.equal(store.dirtyFieldKeys.size, 0);
  assert.equal(store.conflictDiskBody, "");
  conflict = false;
  store.destroy();
}
{
  // An overwrite that cannot be written back leaves a visible conflict rather than a silent failure.
  const fixture = createFixture({
    project: {
      saveEntry: async () => {
        throw new Error("revision conflict");
      },
    },
  });
  const { store } = fixture;
  await openEntry(fixture);
  store.updateDocumentBody("draft");
  store.cancelAutoSave();
  await store.saveDocument();
  assert.notEqual(store.documentConflict, null);
  await store.overwriteConflict();
  assert.notEqual(store.documentConflict, null, "the second conflict is shown again");
  store.destroy();
}
{
  // The recovery copy saves the draft and reports where through the shell error line.
  const fixture = createFixture();
  await openEntry(fixture);
  fixture.store.documentBody = "my draft";
  await fixture.store.saveConflictRecoveryCopy();
  assert.deepEqual(fixture.calls.filter(([name]) => name === "setError").at(-1), [
    "setError",
    "Draft saved as /recovery/a.md",
  ]);
  fixture.store.destroy();
}

// ---- clearSelection ---------------------------------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store, calls } = fixture;
  await openEntry(fixture);
  store.updateDocumentBody("draft");
  store.documentConflict = { paths: [], diagnostics: [] };
  store.editorFullscreen = true;
  calls.length = 0;
  store.clearSelection();
  assert.equal(store.selected, null);
  assert.equal(store.documentBody, "");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(store.documentConflict, null);
  assert.equal(store.editorFullscreen, false);
  assert.equal(store.autoSaveTimer, null, "clearing cancels the autosave timer");
  assert.deepEqual(calls, [["resetSelectionShellState"]], "shell-global state follows through the context");
  store.destroy();
}

// ---- Methods the page passes as bare callbacks keep `this` --------------------------------------------------------
{
  const fixture = createFixture();
  await openEntry(fixture);
  // The page binds these in templates (`onChange={loc.updateDocumentBody}`, `beforeWrite={loc.flushAutoSave}`, ...).
  const { updateDocumentBody, flushAutoSave, setEditorFullscreen, reloadConflict, overwriteConflict } = fixture.store;
  const { saveConflictRecoveryCopy, attachAsset, handleAssetSave, handleAssetDelete, handleAssetReplace } =
    fixture.store;
  updateDocumentBody("typed through a bare callback");
  assert.equal(fixture.store.documentBody, "typed through a bare callback");
  setEditorFullscreen(true);
  assert.equal(fixture.store.editorFullscreen, true);
  assert.equal(await flushAutoSave(), true);
  assert.equal(fixture.concurrency.saves.length, 1);
  for (const callback of [reloadConflict, overwriteConflict, saveConflictRecoveryCopy, attachAsset, handleAssetSave]) {
    assert.equal(typeof callback, "function");
  }
  // With no open dialog the asset handlers return before they touch the project.
  await handleAssetSave({});
  await handleAssetDelete();
  await handleAssetReplace();
  fixture.store.destroy();
}

// ---- Collection location: capture and apply ---------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  store.collectionQuery = {
    section: "lore",
    textSearch: "ann",
    sortField: "created_at",
    sortDir: "desc",
    pageSize: 25,
    page: 2,
    excludedTypes: ["z", "a"],
    viewMode: "flat",
  };
  store.expandedGroups = new Set(["g2", "g1"]);
  store.collectionScrollBySection.lore = 120;
  const captured = store.currentWorkspaceCollectionLocation();
  assert.deepEqual(plain(captured), {
    query: {
      textSearch: "ann",
      sortField: "created_at",
      sortDir: "desc",
      pageSize: 25,
      page: 2,
      excludedTypes: ["a", "z"],
      viewMode: "flat",
    },
    expandedGroups: ["g1", "g2"],
    scrollTop: 120,
  });
  assert.deepEqual(store.collectionQuery.excludedTypes, ["z", "a"], "capturing sorts a copy, not the live list");

  // Scroll precedence: a queued restore for this section, then the live list, then the remembered number.
  store.collectionListElement = { scrollTop: 45 };
  assert.equal(store.currentWorkspaceCollectionLocation().scrollTop, 45);
  store.queueCollectionScroll("lore", 300);
  assert.equal(store.currentWorkspaceCollectionLocation().scrollTop, 300);
  store.pendingCollectionScroll = { section: "timeline", scrollTop: 999 };
  assert.equal(store.currentWorkspaceCollectionLocation().scrollTop, 45, "another section's queued restore is ignored");

  // Applying it to a fresh store restores the query, the open groups and queues the scroll.
  const other = createFixture();
  const applying = other.store.applyWorkspaceCollectionLocation(captured);
  assert.equal(other.store.collectionQueryRestoring, true, "the restoring flag is up while the query is applied");
  await applying;
  assert.equal(other.store.collectionQueryRestoring, false);
  assert.deepEqual(plain(other.store.collectionQuery), { section: "lore", ...captured.query });
  assert.deepEqual([...other.store.expandedGroups], ["g1", "g2"]);
  assert.deepEqual(plain(other.store.pendingCollectionScroll), { section: "lore", scrollTop: 120 });
  assert.equal(other.store.collectionScrollBySection.lore, 120);
  assert.deepEqual(
    plain(other.store.currentWorkspaceCollectionLocation()),
    plain(captured),
    "capture then apply round-trips",
  );
  assert.notEqual(
    other.store.collectionQuery.excludedTypes,
    captured.query.excludedTypes,
    "the applied list is a copy",
  );
  store.destroy();
  other.store.destroy();
}

// ---- Collection scroll: remember and queue ------------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  const { rememberCollectionScroll } = store; // The page hands this to CollectionPane as a bare callback.
  rememberCollectionScroll();
  assert.deepEqual(plain(store.collectionScrollBySection), {}, "no list element, nothing to remember");
  store.collectionListElement = { scrollTop: 77 };
  rememberCollectionScroll();
  assert.equal(store.collectionScrollBySection.lore, 77);
  store.queueCollectionScroll("timeline", 12);
  assert.equal(store.collectionScrollBySection.timeline, 12, "queueing also remembers the number for that section");
  assert.deepEqual(plain(store.pendingCollectionScroll), { section: "timeline", scrollTop: 12 });
  assert.equal(store.collectionScrollBySection.lore, 77, "other sections are untouched");

  // A refresh keeps the user's place: it queues the live scroll position of this section.
  store.collectionListElement = { scrollTop: 33 };
  const epoch = store.collectionRefreshEpoch;
  store.bumpCollectionRefresh();
  assert.equal(store.collectionRefreshEpoch, epoch + 1);
  assert.deepEqual(plain(store.pendingCollectionScroll), { section: "lore", scrollTop: 33 });
  store.collectionListElement = null;
  store.bumpCollectionRefresh();
  assert.equal(
    store.collectionRefreshEpoch,
    epoch + 2,
    "without a list there is nothing to queue, the epoch still bumps",
  );
  store.destroy();
}

// ---- Specialized surface scroll -----------------------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store, state } = fixture;
  const { rememberSpecializedSurfaceScroll } = store; // Bare callback on SpecializedSurface.
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 0, "no surface open, no scroll");
  rememberSpecializedSurfaceScroll(5);
  assert.deepEqual(plain(store.specializedSurfaceScrollByKey), {});

  store.hostView = { plugin: { id: "p" }, view: { id: "v" } };
  assert.equal(store.specializedSurfaceKey(), "plugin:p:v");
  rememberSpecializedSurfaceScroll(40);
  assert.equal(store.specializedSurfaceScrollByKey["plugin:p:v"], 40);
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 40);
  store.specializedSurfaceElement = { scrollTop: 12 };
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 12, "the live element beats the remembered number");
  store.pendingSpecializedSurfaceScroll = { key: "plugin:p:v", scrollTop: 90 };
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 90, "a queued restore beats the live element");
  rememberSpecializedSurfaceScroll(41);
  assert.equal(store.pendingSpecializedSurfaceScroll, null, "the user scrolling cancels the queued restore");
  store.pendingSpecializedSurfaceScroll = { key: "other", scrollTop: 1 };
  rememberSpecializedSurfaceScroll(42);
  assert.notEqual(store.pendingSpecializedSurfaceScroll, null, "a queued restore for another surface is kept");
  store.pendingSpecializedSurfaceScroll = null;

  // Restoring a location queues the number, then scrolls the element once the surface is on screen.
  window.requestAnimationFrame = (callback) => callback();
  // A plain object stands in for the DOM node; $state wraps it in a proxy, so read it back through the store.
  store.specializedSurfaceElement = { scrollTop: 0 };
  store.hostView = null;
  store.section = "houses";
  store.housesView = "tree";
  assert.equal(store.specializedSurfaceKey(), "workspace:houses:tree");
  await store.restoreSpecializedSurfaceScroll({
    kind: "workspace",
    section: "houses",
    view: "tree",
    surfaceScrollTop: 60,
  });
  assert.equal(store.specializedSurfaceElement.scrollTop, 60);
  assert.equal(store.specializedSurfaceScrollByKey["workspace:houses:tree"], 60);
  assert.equal(store.pendingSpecializedSurfaceScroll, null);

  // A paused frame in the other group must not hold the shared navigation guard.
  const frames = [];
  window.requestAnimationFrame = (callback) => frames.push(callback);
  const tree = { kind: "workspace", section: "houses", view: "tree" };
  const restored = store.restoreSpecializedSurfaceScroll({ ...tree, surfaceScrollTop: 80 });
  assert.equal(
    await Promise.race([restored.then(() => true), new Promise((resolve) => setImmediate(() => resolve(false)))]),
    true,
    "restoring the split completes without a paint",
  );
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 80);
  assert.equal(store.specializedSurfaceElement.scrollTop, 60);
  frames.shift()();
  assert.equal(store.specializedSurfaceElement.scrollTop, 80);
  await store.restoreSpecializedSurfaceScroll({ ...tree, surfaceScrollTop: 90 });
  store.specializedSurfaceElement.scrollTop = 42;
  rememberSpecializedSurfaceScroll(42);
  frames.shift()();
  assert.equal(store.currentSpecializedSurfaceScrollTop(), 42, "late frame cannot overwrite manual scroll");
  window.requestAnimationFrame = (callback) => callback();

  // The surface changed before the frame: the element is left alone and the restore stays queued.
  store.specializedSurfaceElement.scrollTop = 0;
  store.section = "lore";
  store.loreWikiOpen = true;
  assert.equal(store.specializedSurfaceKey(), "workspace:lore:wiki");
  await store.restoreSpecializedSurfaceScroll({
    kind: "workspace",
    section: "houses",
    view: "tree",
    surfaceScrollTop: 70,
  });
  assert.equal(store.specializedSurfaceElement.scrollTop, 0);
  assert.deepEqual(plain(store.pendingSpecializedSurfaceScroll), { key: "workspace:houses:tree", scrollTop: 70 });
  store.pendingSpecializedSurfaceScroll = null;

  // Locations without a full surface restore nothing.
  for (const location of [
    { kind: "home" },
    { kind: "settings", section: "general" },
    { kind: "project", section: "overview" },
    { kind: "workspace", section: "lore", view: "default", surfaceScrollTop: 5 },
  ]) {
    await store.restoreSpecializedSurfaceScroll(location);
    assert.equal(store.pendingSpecializedSurfaceScroll, null);
  }
  assert.equal(specializedSurfaceKeyForLocation({ kind: "plugin", key: "p:v", surfaceScrollTop: 0 }), "plugin:p:v");
  assert.equal(
    specializedSurfaceKeyForLocation({ kind: "workspace", section: "lore", view: "wiki", surfaceScrollTop: 0 }),
    "workspace:lore:wiki",
  );
  delete window.requestAnimationFrame;
  store.destroy();
}

// ---- Panes: resize, reset, toggle, dimensions ---------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store, ctx, calls } = fixture;
  const stored = () => JSON.parse(storage.get(workbenchLayoutStorageKey("lore")));
  assert.deepEqual(plain(store.workbenchPaneVisibility), { collection: true, content: true, inspector: true });
  assert.deepEqual(plain(store.workbenchPaneWidths), {
    collection: collectionPaneDefault,
    inspector: inspectorPaneDefault,
  });

  store.resizeWorkbenchPane("collection", 30);
  assert.equal(store.workbenchPaneWidths.collection, collectionPaneDefault + 30);
  assert.equal(store.workbenchPaneWidths.inspector, inspectorPaneDefault);
  assert.equal(store.restoredWorkspacePaneDimensions.collectionWidth, collectionPaneDefault + 30);
  assert.equal(store.restoredWorkspacePaneDimensions.contentWidth, 640, "the content width falls back to 640");
  assert.equal(store.restoredWorkspacePaneDimensions.viewportWidth, 1400);
  assert.deepEqual(stored(), {
    visibility: { collection: true, content: true, inspector: true },
    collectionWidth: collectionPaneDefault + 30,
    inspectorWidth: inspectorPaneDefault,
  });
  store.resizeWorkbenchPane("collection", 10_000);
  assert.equal(store.workbenchPaneWidths.collection, collectionPaneMax, "widths clamp to the maximum");
  store.resizeWorkbenchPane("inspector", -10_000);
  assert.equal(store.workbenchPaneWidths.inspector, inspectorPaneMin, "and to the minimum");
  store.resizeWorkbenchPane("collection", -10_000);
  assert.equal(store.workbenchPaneWidths.collection, collectionPaneMin);
  assert.equal(stored().inspectorWidth, inspectorPaneMin);

  store.resetWorkbenchPane("collection");
  assert.equal(store.workbenchPaneWidths.collection, collectionPaneDefault);
  assert.equal(store.workbenchPaneWidths.inspector, inspectorPaneMin, "resetting one pane keeps the other");
  store.resetWorkbenchPane("inspector");
  assert.equal(store.workbenchPaneWidths.inspector, inspectorPaneDefault);
  assert.deepEqual(plain(store.activePaneDimensions()), {
    collectionWidth: collectionPaneDefault,
    contentWidth: 640,
    inspectorWidth: inspectorPaneDefault,
    viewportWidth: 1400,
  });
  assert.equal(stored().collectionWidth, collectionPaneDefault);
  assert.equal(stored().inspectorWidth, inspectorPaneDefault);

  // Toggling a side pane just flips and stores it.
  await store.toggleWorkbenchPane("collection");
  assert.equal(store.workbenchPaneVisibility.collection, false);
  assert.equal(stored().visibility.collection, false);
  assert.equal(calls.filter(([name]) => name === "flushWritingWebview").length, 0, "side panes need no leave guards");
  await store.toggleWorkbenchPane("collection");
  assert.equal(store.workbenchPaneVisibility.collection, true);

  // Hiding the content column saves first and asks the Language pane, which can refuse.
  store.editorFullscreen = true;
  store.canLeaveLanguageSection = async () => false;
  await store.toggleWorkbenchPane("content");
  assert.equal(store.workbenchPaneVisibility.content, true, "a refusing Language pane keeps the column");
  assert.equal(store.editorFullscreen, true);
  assert.equal(calls.filter(([name]) => name === "flushWritingWebview").length, 1);
  store.canLeaveLanguageSection = async () => true;
  await store.toggleWorkbenchPane("content");
  assert.equal(store.workbenchPaneVisibility.content, false);
  assert.equal(store.editorFullscreen, false, "hiding the content column leaves editor full screen");
  assert.equal(stored().visibility.content, false);
  // Explicit opens reveal content, including a repeated click on the same entry.
  await openEntry(fixture);
  assert.equal(stored().visibility.content, true);
  await store.toggleWorkbenchPane("content");
  assert.equal(store.workbenchPaneVisibility.content, false);
  await openEntry(fixture);
  assert.equal(store.workbenchPaneVisibility.content, true);
  // A failed save keeps the column too.
  store.updateDocumentBody("unsaved");
  fixture.project.saveEntry = async () => {
    throw new Error("disk full");
  };
  await store.toggleWorkbenchPane("content");
  assert.equal(store.workbenchPaneVisibility.content, true, "unsaved text that cannot be saved keeps the column");
  store.cancelAutoSave();

  // Dimensions for a stored location: kept only if the window is the same width.
  await store.restoreWorkspacePaneDimensions({
    collectionWidth: 260,
    contentWidth: 700,
    inspectorWidth: 300,
    viewportWidth: 1400,
  });
  assert.equal(store.restoredWorkspacePaneDimensions.contentWidth, 700);
  await store.restoreWorkspacePaneDimensions({
    collectionWidth: 260,
    contentWidth: 700,
    inspectorWidth: 300,
    viewportWidth: 1402,
  });
  assert.notEqual(
    store.restoredWorkspacePaneDimensions,
    null,
    "two pixels of difference still count as the same window",
  );
  await store.restoreWorkspacePaneDimensions({
    collectionWidth: 260,
    contentWidth: 700,
    inspectorWidth: 300,
    viewportWidth: 1000,
  });
  assert.equal(store.restoredWorkspacePaneDimensions, null, "another window width drops them");
  await store.restoreWorkspacePaneDimensions({
    collectionWidth: 260,
    contentWidth: 700,
    inspectorWidth: 300,
    viewportWidth: 0,
  });
  assert.equal(store.restoredWorkspacePaneDimensions, null);

  store.restoredWorkspacePaneDimensions = {
    collectionWidth: 255,
    contentWidth: 222,
    inspectorWidth: 333,
    viewportWidth: 1400,
  };
  store.collectionPaneElement = { getBoundingClientRect: () => ({ width: 301.4 }) };
  store.contentPaneElement = { getBoundingClientRect: () => ({ width: 0 }) };
  assert.deepEqual(plain(store.currentWorkspacePaneDimensions()), {
    collectionWidth: 255, // The rendered row can be wider than the preferred track.
    contentWidth: 222,
    inspectorWidth: 333,
    viewportWidth: 1400,
  });
  store.destroy();
}

// ---- Effects: the section-keyed reloads -----------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store, state } = fixture;
  assert.equal(store.collectionQuery.section, "lore");
  assert.equal(
    JSON.parse(storage.get("daena:collection-query:lore")).section,
    "lore",
    "the first run persists the query",
  );

  storage.set(
    "daena:collection-query:timeline",
    JSON.stringify({ textSearch: "stored", pageSize: 100, excludedTypes: ["x"], sortField: "updated_at" }),
  );
  storage.set(
    workbenchLayoutStorageKey("timeline"),
    JSON.stringify({
      visibility: { collection: false, content: true, inspector: true },
      collectionWidth: 300,
      inspectorWidth: 350,
    }),
  );
  store.expandedGroups = new Set(["open"]);
  store.restoredWorkspacePaneDimensions = {
    collectionWidth: 1,
    contentWidth: 2,
    inspectorWidth: 3,
    viewportWidth: 1400,
  };
  store.collectionQuery.page = 4;
  state.section = "timeline";
  flushSync();
  assert.equal(store.collectionQuery.section, "timeline");
  assert.equal(store.collectionQuery.textSearch, "stored", "the section's stored query is loaded");
  assert.equal(store.collectionQuery.pageSize, 100);
  assert.equal(store.collectionQuery.page, 0);
  assert.deepEqual(store.collectionQuery.excludedTypes, ["x"]);
  assert.equal(store.expandedGroups.size, 0, "open groups are cleared");
  assert.equal(store.collectionQueryRestoring, true, "the restoring flag stays up until the next tick");
  assert.equal(store.workbenchPaneVisibility.collection, false, "the section's pane layout is loaded");
  assert.deepEqual(plain(store.workbenchPaneWidths), { collection: 300, inspector: 350 });
  assert.equal(store.restoredWorkspacePaneDimensions, null, "restored pane dimensions are dropped");
  assert.equal(JSON.parse(storage.get("daena:collection-query:timeline")).textSearch, "stored");
  assert.equal(
    JSON.parse(storage.get("daena:collection-query:lore")).section,
    "lore",
    "the old section's key is left alone",
  );
  await svelteTick();
  assert.equal(store.collectionQueryRestoring, false);

  // Edits to the query are persisted under the current section's key.
  store.collectionQuery.textSearch = "typed";
  flushSync();
  assert.equal(JSON.parse(storage.get("daena:collection-query:timeline")).textSearch, "typed");
  assert.equal(JSON.parse(storage.get("daena:collection-query:lore")).textSearch, "");

  // Effects stop with the store: a later section change is not seen.
  store.destroy();
  state.section = "lore";
  flushSync();
  assert.equal(store.collectionQuery.section, "timeline");
}

// Two live locations share storage defaults, including for sections they have yet to visit.
{
  const left = createFixture().store;
  const right = createFixture({ keepStorage: true }).store;
  left.projectHomeOpen = right.projectHomeOpen = false;
  left.setPanelWidth(910);
  right.setPanelWidth(750);
  left.collectionQuery.textSearch = "river";
  left.collectionQuery.excludedTypes.push("place");
  left.toggleGroup("person");
  left.queueCollectionScroll("lore", 125);
  left.resizeWorkbenchPane("collection", 30);
  await left.toggleWorkbenchPane("inspector");
  assert.deepEqual(plain(right.collectionQuery.excludedTypes), []);
  assert.equal(right.workbenchPaneVisibility.inspector, true);
  assert.equal(right.workbenchPaneWidths.collection, collectionPaneDefault);
  left.collectionQuery.page = 3;
  const initial = plain(left.currentShellLocation());

  right.collectionQuery.textSearch = "hill";
  right.toggleGroup("place");
  right.queueCollectionScroll("lore", 72);
  right.resizeWorkbenchPane("collection", -20);
  flushSync();
  const other = plain(right.currentShellLocation());
  const fresh = createFixture({ keepStorage: true }).store;
  assert.equal(fresh.collectionQuery.textSearch, "hill");
  assert.equal(fresh.workbenchPaneWidths.collection, collectionPaneDefault - 20);
  assert.equal(fresh.expandedGroups.size, 0);
  assert.deepEqual(plain(fresh.collectionScrollBySection), {});
  fresh.destroy();

  await left.switchSection("timeline");
  left.collectionQuery.textSearch = "winter";
  left.resizeWorkbenchPane("inspector", 40);
  await right.switchSection("timeline");
  assert.equal(right.collectionQuery.textSearch, "winter", "first entry reads the latest default");
  assert.equal(right.workbenchPaneWidths.inspector, inspectorPaneDefault + 40);
  right.collectionQuery.textSearch = "summer";
  await left.switchSection("lore");
  await right.switchSection("lore");
  assert.deepEqual(plain(left.currentShellLocation()), initial);
  assert.equal(left.workbenchPaneVisibility.inspector, false);
  assert.deepEqual(plain(right.currentShellLocation()), other);
  assert.equal(right.workbenchPaneVisibility.inspector, true);

  left.collectionQuery.textSearch = "newer";
  left.toggleGroup("person");
  left.queueCollectionScroll("lore", 99);
  left.resizeWorkbenchPane("collection", 20);
  await left.switchSection("timeline");
  assert.equal(left.collectionQuery.textSearch, "winter");
  assert.equal(await left.restoreShellLocation(initial), true);
  assert.deepEqual(plain(left.currentShellLocation()), initial, "explicit history wins over local and shared values");
  await left.switchSection("timeline");
  await left.switchSection("lore");
  assert.deepEqual(plain(left.currentShellLocation()), initial);
  assert.deepEqual(plain(right.currentShellLocation()), other);

  await right.switchSection("timeline");
  assert.equal(right.collectionQuery.textSearch, "summer");
  await right.switchSection("lore");
  left.specializedSurfaceScrollByKey["workspace:lore:wiki"] = 35;
  left.resetProjectWorkbench();
  assert.equal(left.expandedGroups.size, 0);
  assert.deepEqual(plain(left.collectionScrollBySection), {});
  assert.deepEqual(plain(left.specializedSurfaceScrollByKey), {});
  assert.equal(left.restoredWorkspacePaneDimensions, null);
  await left.switchSection("timeline");
  assert.equal(left.collectionQuery.textSearch, "summer", "project reset discards inactive section state");
  assert.deepEqual(plain(right.currentShellLocation()), other);
  left.destroy();
  right.destroy();
}

// A divider can resize or fold a panel without changing the window.
{
  const { store } = createFixture();
  store.setPanelWidth(850.3);
  const panes = { collectionWidth: 250, contentWidth: 550, inspectorWidth: 300, viewportWidth: 850 };
  await store.restoreWorkspacePaneDimensions(panes);
  assert.deepEqual(plain(store.currentWorkspacePaneDimensions()), panes);
  store.setPanelWidth(620);
  store.setPanelWidth(0);
  assert.equal(store.activePaneDimensions().viewportWidth, 620);
  assert.deepEqual(plain(store.currentWorkspacePaneDimensions()), { ...panes, viewportWidth: 620 });
  assert.equal(panes.viewportWidth, 850, "resizing leaves history untouched");
  await store.restoreWorkspacePaneDimensions(panes);
  assert.equal(store.restoredWorkspacePaneDimensions, null);
  store.setPanelWidth(852);
  await store.restoreWorkspacePaneDimensions(panes);
  assert.equal(store.activePaneDimensions().collectionWidth, 250);

  // An untouched layout has no history override to supply its widths when display:none zeros the DOM.
  store.restoredWorkspacePaneDimensions = null;
  let visible = true;
  const pane = (width) => ({ getBoundingClientRect: () => ({ width: visible ? width : 0 }) });
  store.collectionPaneElement = pane(220);
  store.contentPaneElement = pane(471);
  store.inspectorPaneElement = pane(703);
  store.setPanelWidth(780);
  const measured = store.currentWorkspacePaneDimensions();
  visible = false;
  store.setPanelWidth(0);
  assert.deepEqual(store.currentWorkspacePaneDimensions(), measured);
  visible = true;
  store.setPanelWidth(900);
  assert.equal(store.currentWorkspacePaneDimensions().viewportWidth, 900);
  store.destroy();
}

// A narrow grid stacks all three panels. Their rendered widths must never become desktop preferences.
{
  const { store } = createFixture();
  const stacked = { getBoundingClientRect: () => ({ width: 576 }) };
  store.collectionPaneElement = store.contentPaneElement = store.inspectorPaneElement = stacked;
  store.setPanelWidth(610);
  const captured = store.currentWorkspacePaneDimensions();
  assert.deepEqual(captured, {
    viewportWidth: 610,
    collectionWidth: collectionPaneDefault,
    contentWidth: 576,
    inspectorWidth: inspectorPaneDefault,
  });
  await store.restoreWorkspacePaneDimensions(captured);
  store.setPanelWidth(1220);
  assert.equal(store.activePaneDimensions().collectionWidth, collectionPaneDefault);
  assert.equal(store.activePaneDimensions().inspectorWidth, inspectorPaneDefault);
  store.resizeWorkbenchPane("collection", 23);
  store.resizeWorkbenchPane("inspector", 44);
  store.setPanelWidth(610);
  const custom = store.currentWorkspacePaneDimensions();
  assert.equal(custom.collectionWidth, collectionPaneDefault + 23);
  assert.equal(custom.inspectorWidth, inspectorPaneDefault + 44);
  await store.restoreWorkspacePaneDimensions({ ...captured, collectionWidth: 576, inspectorWidth: 576 });
  store.setPanelWidth(1220);
  assert.equal(store.activePaneDimensions().collectionWidth, custom.collectionWidth, "old full-row widths are ignored");
  assert.equal(store.activePaneDimensions().inspectorWidth, custom.inspectorWidth);
  store.destroy();
}

// ---- Effects: the scope reset and the collection fetch --------------------------------------------------------
{
  timers.clear();
  const requests = [];
  const fixture = createFixture({
    project: {
      queryEntities: (query) => {
        const request = { query, ...deferred() };
        requests.push(request);
        return request.promise;
      },
    },
  });
  const { store, state, calls } = fixture;
  const page = (items, extra = {}) => ({
    items,
    total: items.length,
    offset: 0,
    limit: 50,
    has_more: false,
    type_counts: [],
    ...extra,
  });
  assert.deepEqual(plain(store.collectionPage), plain(emptyEntityPage()));

  // Not ready: no query, an empty page.
  assert.equal(store.collectionLoading, false);
  assert.equal(timers.size, 0);

  state.ready = true;
  state.projectInfo = { root: "/project" };
  flushSync();
  assert.equal(store.collectionLoading, true, "an open project starts loading");
  assert.equal([...timers.values()].at(-1).ms, 0, "an empty search fetches without delay");
  fireTimers();
  assert.deepEqual(plain(requests[0].query), {
    entityTypes: ["daena.lore:character"],
    excludedEntityTypes: [],
    sortField: "name",
    sortDirection: "asc",
    offset: 0,
    limit: 50,
  });
  requests[0].resolve(page([entity("a"), entity("b")]));
  await tick();
  assert.deepEqual(
    store.collectionPage.items.map((item) => item.id),
    ["a", "b"],
  );
  assert.equal(store.collectionLoading, false);
  assert.equal(
    calls.filter(([name]) => name === "upsertEntityInCache").length,
    2,
    "fetched entries enter the entity cache",
  );

  // A search is debounced, and a newer request makes an older answer irrelevant.
  store.collectionQuery.textSearch = "  ann ";
  flushSync();
  assert.equal(store.collectionPage.items.length, 0, "a new scope empties the page");
  assert.equal([...timers.values()].at(-1).ms, 180, "a search waits 180ms");
  assert.equal(requests.length, 1, "nothing is asked before the debounce ends");
  store.collectionQuery.textSearch = "annie";
  flushSync();
  assert.equal(timers.size, 1, "retyping cancels the pending timer");
  fireTimers();
  assert.equal(requests[1].query.query, "annie");
  store.collectionQuery.sortDir = "desc";
  flushSync();
  fireTimers();
  assert.equal(requests[2].query.sortDirection, "desc");
  requests[2].resolve(page([entity("c")]));
  await tick();
  requests[1].resolve(page([entity("stale")]));
  await tick();
  assert.deepEqual(
    store.collectionPage.items.map((item) => item.id),
    ["c"],
    "an answer to an older request is dropped",
  );
  assert.equal(store.collectionLoading, false);

  assert.equal(store.collectionConfirmed, true);
  store.setCollectionSearch("");
  assert.equal(store.collectionConfirmed, false, "clearing search invalidates results before the next render");
  store.setCollectionSearch("annie");

  store.bumpCollectionRefresh();
  flushSync();
  assert.equal(store.collectionLoading, true);
  assert.equal(store.collectionConfirmed, true, "a background refresh keeps the same result mounted");

  // A scope change resets the page index; a plain page change does not.
  store.collectionQuery.page = 2;
  flushSync();
  assert.equal(store.collectionQuery.page, 2);
  fireTimers();
  assert.equal(requests[3].query.offset, 100, "the page index becomes an offset");
  store.collectionQuery.pageSize = 25;
  flushSync();
  assert.equal(store.collectionQuery.page, 0, "changing the page size goes back to the first page");
  // While a stored query is being applied the scope may change without a reset.
  store.collectionQueryRestoring = true;
  store.collectionQuery.page = 3;
  store.collectionQuery.excludedTypes = ["x"];
  flushSync();
  assert.equal(store.collectionQuery.page, 3, "the restoring flag keeps the page");
  store.collectionQueryRestoring = false;
  fireTimers();

  // Asking for a page past the end moves to the last page instead of showing nothing.
  const before = requests.length;
  const last = requests.at(-1);
  last.resolve(page([], { total: 120 }));
  await tick();
  assert.equal(store.collectionQuery.page, 4, "120 entries at 25 per page end on page index 4");
  assert.equal(requests.length, before, "the correction does not itself resolve a page");

  // Failures show an error and an empty page.
  flushSync();
  fireTimers();
  requests.at(-1).reject(new Error("boom"));
  await tick();
  assert.notEqual(store.collectionError, "");
  assert.equal(store.collectionPage.items.length, 0);
  assert.equal(store.collectionLoading, false);

  // The Writing manuscript outline loads itself, so the page fetch stays quiet there.
  state.section = "writing";
  flushSync();
  const asked = requests.length;
  fireTimers();
  assert.equal(requests.length, asked, "grouped manuscripts without a search ask nothing");
  assert.equal(store.collectionLoading, false);
  assert.equal(store.manuscriptOutlineLoading, true);
  requests.at(-1).reject(new Error("Outline failed"));
  await tick();
  assert.match(store.collectionError, /Outline failed/, "a failed outline is not an empty library");
  store.bumpCollectionRefresh();
  flushSync();
  requests.at(-1).resolve(page([]));
  await tick();
  assert.equal(store.collectionError, "", "retry clears the outline error");
  store.bumpCollectionRefresh();
  flushSync();
  const staleOutline = requests.at(-1);
  const retried = requests.length;
  state.writingView = "scenes";
  flushSync();
  fireTimers();
  assert.equal(requests.length, retried + 1, "other Writing tabs fetch their page");
  staleOutline.reject(new Error("Previous manuscript request"));
  await tick();
  assert.equal(store.collectionError, "", "an earlier manuscript error cannot replace another tab");

  // Closing the project empties the page and stops loading.
  state.ready = false;
  flushSync();
  assert.equal(store.collectionLoading, false);
  assert.equal(store.collectionPage.items.length, 0);
  store.destroy();
}

// A split changes presentation per group. Temporary panels must not mutate stored columns.
{
  const { store, calls } = createFixture();
  const key = workbenchLayoutStorageKey("writing");
  storage.delete(key);
  assert.equal(loadWorkbenchLayout("writing").visibility.inspector, false);
  storage.set(key, JSON.stringify({ visibility: { inspector: true } }));
  assert.equal(loadWorkbenchLayout("writing").visibility.inspector, true);
  storage.delete(key);
  store.workbenchPaneVisibility = { collection: true, content: true, inspector: true };
  store.resizeWorkbenchPane("inspector", 25);
  const before = storage.get(workbenchLayoutStorageKey("lore"));
  const visible = () => [store.layout.collection, !store.layout.covered, store.layout.inspector];
  for (const width of [1181, 761, 760]) {
    store.setPanelWidth(width);
    assert.deepEqual(visible(), [true, false, false], "no selection shows just the list at every width");
  }
  const entry = store.ctx.entities[0];
  await store.selectEntity(entry, true);
  assert.deepEqual(visible(), [false, true, false]);
  const flushes = () => calls.filter(([name]) => name === "flushWritingWebview").length;
  const afterSelection = flushes();
  store.togglePanel("collection");
  assert.deepEqual(visible(), [true, false, false]);
  store.togglePanel("inspector");
  assert.deepEqual(visible(), [false, false, true]);
  store.togglePanel("inspector");
  assert.deepEqual(visible(), [false, true, false]);
  store.togglePanel("collection");
  await store.selectEntity(entry, true);
  assert.deepEqual(visible(), [false, true, false], "reselect returns to the same document");
  store.setPanelWidth(761);
  assert.deepEqual(visible(), [true, true, false]);
  store.setPanelWidth(1180);
  store.togglePanel("inspector");
  assert.deepEqual(visible(), [false, true, true]);
  store.setPanelWidth(0);
  assert.deepEqual(visible(), [false, true, true], "folding preserves presentation");
  store.setPanelWidth(1181);
  assert.deepEqual(visible(), [true, true, true]);
  store.layoutMode = "focus";
  assert.deepEqual(visible(), [false, true, false]);
  store.layoutMode = "browse";
  assert.deepEqual(visible(), [true, false, false]);
  store.revealEntry(entry);
  assert.deepEqual(visible(), [true, true, true]);
  assert.equal(storage.get(workbenchLayoutStorageKey("lore")), before);
  assert.equal(flushes(), afterSelection, "changing presentation does not request a save");
  store.destroy();
}

// A saved editor-only split must not strand a filtered or failed collection.
for (const section of ["language", "maps"]) {
  const { store } = createFixture();
  store.section = section;
  flushSync();
  store.setPanelWidth(1181);
  store.workbenchPaneVisibility = { collection: false, content: true, inspector: false };
  store.setCollectionSearch("missing");
  assert.equal(store.layout.collection, true);
  store.setCollectionSearch("");
  store.collectionQuery.excludedTypes = ["hidden"];
  assert.equal(store.layout.collection, true);
  store.clearCollectionFilters();
  store.collectionError = "Unavailable";
  assert.equal(store.layout.collection, true);
  store.collectionError = "";
  assert.equal(store.layout.collection, false, "recovery leaves the saved split intact");
  store.destroy();
}

// All pane combinations, including older preferences with no usable pane.
for (const section of ["language", "lore"]) {
  for (let mask = 0; mask < 8; mask++) {
    const { store } = createFixture();
    const visibility = { collection: !!(mask & 1), content: !!(mask & 2), inspector: !!(mask & 4) };
    storage.set(workbenchLayoutStorageKey(section), JSON.stringify({ visibility }));
    const loaded = loadWorkbenchLayout(section).visibility;
    assert.equal(
      loaded.content,
      visibility.content || !(visibility.collection || (section === "lore" && visibility.inspector)),
    );
    store.section = section;
    flushSync();
    store.workbenchPaneVisibility = loaded;
    for (const pane of ["collection", "content", "inspector"]) {
      const others = Object.keys(loaded).filter(
        (key) => key !== pane && (section !== "language" || key !== "inspector"),
      );
      assert.equal(store.canToggleWorkbenchPane(pane), !loaded[pane] || others.some((key) => loaded[key]));
      if (!store.canToggleWorkbenchPane(pane)) {
        await store.toggleWorkbenchPane(pane);
        assert.equal(store.workbenchPaneVisibility[pane], true);
      }
    }
    if (section === "lore") {
      for (const action of ["create", "row", "quick"]) {
        store.workbenchPaneVisibility = { ...loaded };
        const target = store.ctx.entities[action === "quick" ? 1 : 0];
        if (action === "quick") await store.selectSearchResult(target);
        else await store.selectEntity(target, action === "row");
        assert.equal(store.selected.id, target.id);
        assert.equal(store.workbenchPaneVisibility.content, true, action);
        assert.equal(store.workbenchPaneVisibility.collection, loaded.collection);
        assert.equal(store.workbenchPaneVisibility.inspector, loaded.inspector);
      }
    }
    store.destroy();
  }
}

{
  const fixture = createFixture();
  const { store, state } = fixture;
  await openEntry(fixture);
  assert.equal(store.expandedGroups.has("daena.lore:character"), true);
  store.toggleGroup("daena.lore:character");
  store.collectionQuery.page = 2;
  store.collectionListElement = { scrollTop: 145, querySelector: () => null };
  store.projectHomeOpen = false;
  flushSync();
  store.setCollectionSearch("b");
  flushSync();
  assert.equal(store.collectionQuery.page, 0);
  store.collectionPage = { ...emptyEntityPage(), items: [state.entities[1], state.entities[0]], total: 2 };
  store.collectionLoading = true;
  assert.equal(store.searchMatch, null, "never open stale results while loading");
  store.collectionLoading = false;
  assert.equal(store.searchMatch.id, "b");
  assert.equal(store.selected.id, "a", "typing does not navigate");
  store.searchIndex = 1;
  assert.equal(store.searchMatch.id, "a");
  await store.selectEntity(state.entities[1]);
  store.collectionListElement.scrollTop = 0;
  store.setCollectionSearch("");
  flushSync();
  await svelteTick();
  assert.equal(store.collectionQuery.page, 2);
  assert.equal(store.collectionListElement.scrollTop, 145);
  assert.equal(store.expandedGroups.size, 0, "search leaves the underlying group state intact");
  assert.equal(store.searchMatch, null);
  store.collectionQuery.excludedTypes = ["daena.lore:character"];
  store.clearCollectionFilters();
  assert.equal(store.collectionQuery.excludedTypes.length, 0);
  assert.ok(store.expandedGroups.has("daena.lore:character"));
  store.destroy();
}

// ---- Groups, outline, kinship and appearance labels -----------------------------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  store.toggleGroup("person");
  assert.deepEqual([...store.expandedGroups], ["person"]);
  const before = store.expandedGroups;
  store.toggleGroup("place");
  assert.notEqual(store.expandedGroups, before, "toggling replaces the set so the template updates");
  store.toggleGroup("person");
  assert.deepEqual([...store.expandedGroups], ["place"]);
  store.toggleManuscriptOutlineNode("m1");
  store.toggleManuscriptOutlineNode("m2");
  store.toggleManuscriptOutlineNode("m1");
  assert.deepEqual([...store.manuscriptExpanded], ["m2"]);

  assert.equal(store.kinshipRefreshEpoch, 0);
  store.bumpKinshipRefresh();
  assert.equal(store.kinshipRefreshEpoch, 1);

  store.writingAppearanceLabels = { x: "y" };
  await store.refreshWritingAppearanceLabels();
  assert.deepEqual(plain(store.writingAppearanceLabels), {}, "no selection, no labels");
  await openEntry(fixture);
  store.writingAppearanceLabels = { x: "y" };
  await store.refreshWritingAppearanceLabels();
  assert.deepEqual(plain(store.writingAppearanceLabels), {}, "no Writing links, no labels");
  store.destroy();
}

// Language history uses the owning store's shortcut dispatcher only while mounted.
{
  const { store, calls } = createFixture();
  for (const shortcut of ["history-back", "history-forward"]) {
    const message = { kind: "shortcut", shortcut };
    store.languageWebview.mounted = true;
    store.handleLanguageStateEvent(message);
    assert.deepEqual(calls.at(-1), ["runShellShortcut", shortcut]);
    store.languageWebview.mounted = false;
    const before = calls.length;
    store.handleLanguageStateEvent(message);
    assert.equal(calls.length, before);
  }
  store.destroy();
}

// ---- Which surface is open: derived gates and the surface key ---------------------------------------------------------
{
  const { store } = createFixture();
  assert.equal(store.projectHomeOpen, true, "a store starts on the home page");
  assert.equal(store.section, "lore");
  assert.equal(store.specializedSurfaceKey(), null);
  assert.equal(store.projectionSandboxKey(), null);
  assert.equal(store.projectionSandboxOpen(), false);

  store.sandboxView = { plugin: { id: "daena.lore" }, view: { id: "graph" }, renderer: "webview" };
  assert.equal(store.projectionSandboxKey(), "lore");
  assert.equal(store.projectionSandboxOpen("lore"), true);
  assert.equal(store.projectionSandboxOpen("timeline"), false);
  assert.equal(store.specializedSurfaceKey(), "workspace:lore:graph", "a projection is matched before a plain sandbox");
  assert.equal(store.currentWorkspaceLocationView(), "graph");
  store.sandboxView = { plugin: { id: "p" }, view: { id: "v" }, renderer: "webview" };
  assert.equal(store.projectionSandboxKey(), null);
  assert.equal(store.specializedSurfaceKey(), "plugin:p:v");
  // The maps editor is a sandbox view too, but not a scrollable surface.
  store.sandboxView = { plugin: { id: "m" }, view: { id: "maps" }, renderer: "maps" };
  assert.equal(store.specializedSurfaceKey(), null);
  assert.equal(store.mapSurfaceOpen, false, "the maps surface needs the maps section");
  store.section = "maps";
  assert.equal(store.mapSurfaceOpen, true);
  store.sandboxView = { plugin: { id: "m" }, view: null, renderer: "maps" };
  assert.equal(store.mapSurfaceOpen, false, "the welcome screen is not an open map");
  store.sandboxView = null;

  store.section = "writing";
  store.writingView = "reference";
  assert.equal(store.currentWorkspaceLocationView(), "reference");
  store.selected = entity("w", { entity_type: "daena.writing:manuscript" });
  assert.equal(store.writingEntrySelected, true, "a manuscript is edited in the Writing webview");
  store.selected = entity("c", { entity_type: "daena.lore:character" });
  assert.equal(store.writingEntrySelected, false);
  store.section = "lore";
  store.selected = entity("w", { entity_type: "daena.writing:manuscript" });
  assert.equal(store.writingEntrySelected, false, "only in the Writing section");
  store.selected = null;
  store.loreWikiOpen = true;
  assert.equal(store.currentWorkspaceLocationView(), "wiki");
  assert.equal(store.specializedSurfaceKey(), "workspace:lore:wiki");
  store.destroy();
}

// ---- Effects: the wiki closes with Lore, the Writing and Timeline tabs are clamped -----------------------------------
{
  const fixture = createFixture();
  const { store, state } = fixture;
  store.section = "lore";
  store.loreWikiOpen = true;
  store.loreWikiEntityId = "a";
  flushSync();
  assert.equal(store.loreWikiOpen, true, "the wiki stays open in Lore");
  store.section = "timeline";
  flushSync();
  assert.equal(store.loreWikiOpen, false, "leaving Lore closes the wiki");
  assert.equal(store.loreWikiEntityId, null);

  // The tab clamp waits for installed modules, then falls back to the first tab that exists.
  state.collectionTabs = {
    writing: [{ id: "manuscripts" }, { id: "reference" }],
    timeline: [{ id: "events" }, { id: "calendars" }],
  };
  store.writingView = "gone";
  store.timelineView = "also-gone";
  flushSync();
  assert.equal(store.writingView, "gone", "nothing is clamped before the modules are known");
  state.moduleCount = 3;
  flushSync();
  assert.equal(store.writingView, "manuscripts");
  assert.equal(store.timelineView, "events");
  store.writingView = "reference";
  flushSync();
  assert.equal(store.writingView, "reference", "a tab that exists is kept");

  // The Language list is refreshed once per visit and opens only a confirmed result.
  timers.clear();
  const languages = deferred();
  store.ctx.project.queryEntities = () => languages.promise;
  store.projectHomeOpen = false;
  state.ready = true;
  state.projectInfo = { root: "/project" };
  state.collectionEntities = [entity("b")];
  const epoch = store.collectionRefreshEpoch;
  store.section = "language";
  flushSync();
  assert.equal(store.collectionRefreshEpoch, epoch + 1, "arriving in Language refreshes the list");
  assert.equal(store.languageListRefreshed, true);
  assert.equal(store.selected, null, "a stale page cannot mount the Language editor");
  fireTimers();
  languages.resolve({ ...emptyEntityPage(), items: [entity("a")], total: 1 });
  await tick();
  await tick();
  assert.equal(store.selected?.id, "a", "the first language opens when none is selected");
  store.bumpCollectionRefresh();
  flushSync();
  assert.equal(store.languageListRefreshed, true, "staying keeps the flag, so the list is not refreshed again");
  store.section = "lore";
  flushSync();
  assert.equal(store.languageListRefreshed, false, "leaving resets it for the next visit");
  store.clearSelection();
  store.destroy();
}

// ---- Effects: the pending collection scroll waits for the list, then applies once -------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  const list = { scrollTop: 0 };
  store.collectionListElement = list;
  store.projectHomeOpen = false;
  store.queueCollectionScroll("lore", 240);
  store.hostView = { plugin: { id: "p" }, view: { id: "v" } };
  flushSync();
  assert.notEqual(store.pendingCollectionScroll, null, "a full surface hides the list: the scroll waits");
  store.hostView = null;
  store.collectionLoading = true;
  flushSync();
  assert.notEqual(store.pendingCollectionScroll, null, "a loading list: the scroll waits");
  store.collectionLoading = false;
  flushSync();
  assert.equal(store.pendingCollectionScroll, null, "the queued scroll is taken");
  await svelteTick();
  assert.equal(store.collectionListElement.scrollTop, 240);
  assert.equal(store.collectionScrollBySection.lore, 240);
  store.destroy();
}

// Tree and Houses retain separate targets. Switching the entry must not rename the tree tab.
{
  const { store, state } = createFixture();
  const house = (id) => entity(id, { name: "House " + id, entity_type: "daena.houses:house" });
  state.entities = [house("A"), house("B")];
  await store.switchSection("houses");
  await store.switchHousesView("tree");
  store.treeRootId = "A";
  store.clearSelection();
  const live = () => houseTreeTabPresentation(store, state.entities);
  assert.equal(live().tooltip, "Houses / Tree / House A");
  await store.switchHousesView("houses");
  await store.selectEntity(state.entities[1], false);
  await store.switchHousesView("tree");
  assert.equal(store.selected.id, "B");
  assert.equal(live().tooltip, "Houses / Tree / House A");
  assert.deepEqual(houseTreeTabPresentation(store.currentShellLocation(), state.entities), live());
  await store.switchHousesView("tree");
  assert.equal(live().tooltip, "Houses / Tree", "a rootless tree ignores the retained selection");
  store.destroy();
}

// ---- Location capture and restore: a workspace location round-trips ------------------------------------------------------
{
  window.requestAnimationFrame = (callback) => callback();
  const fixture = createFixture();
  const { store, state, calls } = fixture;
  state.ready = true;
  state.projectInfo = { root: "/project" };
  state.entities = [entity("a"), entity("b"), entity("tree-root")];
  state.collectionTabs = {
    writing: [
      { id: "manuscripts", entityTypes: ["daena.writing:manuscript"] },
      { id: "reference", entityTypes: ["daena.writing:reference-page"] },
    ],
    timeline: [{ id: "events", entityTypes: [] }],
  };
  state.moduleCount = 2;
  flushSync();

  // A Writing location with a tab, an entry, a query, open groups, scroll and pane widths.
  await store.switchSection("writing");
  await store.switchWritingView("reference");
  await store.selectEntity(state.entities[0], false);
  timers.clear();
  store.collectionQuery.textSearch = "ann";
  store.collectionQuery.sortDir = "desc";
  store.collectionQuery.pageSize = 25;
  store.collectionQuery.excludedTypes = ["x", "a"];
  store.expandedGroups = new Set(["place", "person"]);
  flushSync();
  store.collectionQuery.page = 0;
  store.collectionScrollBySection.writing = 120;
  store.restoredWorkspacePaneDimensions = {
    collectionWidth: 301,
    contentWidth: 702,
    inspectorWidth: 333,
    viewportWidth: 1400,
  };
  const writing = store.currentShellLocation();
  assert.equal(writing.kind, "workspace");
  assert.equal(writing.section, "writing");
  assert.equal(writing.view, "reference");
  assert.equal(writing.writingView, "reference");
  assert.equal(writing.entityId, "a");
  assert.deepEqual(plain(writing.collection), {
    query: {
      textSearch: "ann",
      sortField: "name",
      sortDir: "desc",
      pageSize: 25,
      page: 0,
      excludedTypes: ["a", "x"],
      viewMode: "grouped",
    },
    expandedGroups: ["person", "place"],
    scrollTop: 120,
  });
  assert.deepEqual(plain(writing.panes), {
    collectionWidth: 301,
    contentWidth: 702,
    inspectorWidth: 333,
    viewportWidth: 1400,
  });
  const snapshot = plain(writing);

  // Go somewhere else: the home page, with no entry open.
  await store.openProjectHome();
  assert.equal(store.projectHomeOpen, true);
  assert.deepEqual(store.currentShellLocation(), { kind: "home" });
  store.clearSelection();
  store.writingView = "manuscripts";
  store.section = "lore";
  store.collectionQuery.textSearch = "";
  flushSync();
  calls.length = 0;

  assert.equal(await store.restoreShellLocation(writing), true, "the restored location is the one that was captured");
  assert.deepEqual(
    plain(store.currentShellLocation()),
    snapshot,
    "capture, restore and capture again is a fixed point",
  );
  assert.equal(store.section, "writing");
  assert.equal(store.writingView, "reference");
  assert.equal(store.projectHomeOpen, false);
  assert.equal(store.selected?.id, "a");
  assert.equal(store.collectionQuery.textSearch, "ann");
  assert.deepEqual([...store.expandedGroups].sort(), ["person", "place"]);
  assert.equal(store.collectionScrollBySection.writing, 120);
  assert.deepEqual(plain(store.restoredWorkspacePaneDimensions), plain(writing.panes));
  const flags = calls.filter(([name]) => name === "restoring");
  assert.deepEqual(flags, [
    ["restoring", true],
    ["restoring", false],
  ]);
  assert.deepEqual(calls[0], ["restoring", true], "the restore flag goes up first");
  assert.deepEqual(calls.at(-1), ["restoring", false], "and comes down last");
  assert.ok(
    calls.some(([name]) => name === "recordShellDeparture"),
    "the switches inside a restore still hand their departures to the page, which ignores them while restoring",
  );

  // An entry that no longer exists is dropped, and the location still restores (without the entry).
  const gone = { ...plain(writing), entityId: "missing" };
  state.entities = state.entities.filter((candidate) => candidate.id !== "missing");
  assert.equal(await store.restoreShellLocation(gone), true, "a missing entry restores the rest of the location");
  assert.equal(store.selected, null);

  // Houses tree: the root comes from entityId, the session from module state.
  const tree = {
    kind: "workspace",
    section: "houses",
    view: "tree",
    entityId: "tree-root",
    writingView: store.writingView,
    timelineView: store.timelineView,
    collection: plain(writing.collection),
    panes: plain(writing.panes),
    surfaceScrollTop: 0,
    moduleState: { rootId: "tree-root", nonsense: 1 },
  };
  const nonce = store.treeRestoreNonce;
  assert.equal(await store.restoreShellLocation(tree), true);
  assert.equal(store.section, "houses");
  assert.equal(store.housesView, "tree");
  assert.equal(store.treeRootId, "tree-root");
  assert.deepEqual(plain(store.treeSession), { rootId: "tree-root", nonsense: 1 });
  assert.equal(store.treeRestoreNonce, nonce + 1, "the tree is told to rebuild");
  assert.equal(store.selected, null, "a tree location selects no entry");
  assert.deepEqual(plain(store.currentShellLocation().moduleState), { rootId: "tree-root", nonsense: 1 });
  assert.equal(store.specializedSurfaceKey(), "workspace:houses:tree");
  state.entities = state.entities.filter((candidate) => candidate.id !== "tree-root");
  assert.equal(await store.restoreShellLocation(tree), true);
  assert.equal(store.treeRootId, null, "an archived tree root reopens on the tree landing page");
  assert.equal(store.treeSession, null);

  // Language: the pane goes to the Language bridge, which answers by setting the pane.
  const language = {
    ...tree,
    section: "language",
    view: "default",
    entityId: null,
    moduleState: { pane: "grammar" },
  };
  calls.length = 0;
  assert.equal(await store.restoreShellLocation(language), true);
  assert.deepEqual(
    calls.find(([name]) => name === "requestLanguagePane"),
    ["requestLanguagePane", "grammar"],
  );
  assert.deepEqual(plain(store.currentShellLocation().moduleState), { pane: "grammar" });
  store.clearSelection();

  // Lore wiki and the World graph reopen through openWorkspaceView.
  state.adminPlugins = [{ id: "daena.lore", enabled: true }];
  const wiki = {
    kind: "workspace",
    section: "lore",
    view: "wiki",
    entityId: null,
    writingView: store.writingView,
    timelineView: store.timelineView,
    collection: plain(writing.collection),
    panes: plain(writing.panes),
    surfaceScrollTop: 0,
    moduleState: null,
  };
  assert.equal(await store.restoreShellLocation(wiki), true);
  assert.equal(store.loreWikiOpen, true);
  assert.equal(store.currentWorkspaceLocationView(), "wiki");
  assert.equal(await store.restoreShellLocation({ ...wiki, view: "graph" }), true);
  assert.equal(store.projectionSandboxKey(), "lore");
  assert.equal(store.loreWikiOpen, false, "opening the graph closes the wiki");
  assert.equal(await store.restoreShellLocation({ ...wiki, view: "library" }), true);
  assert.equal(store.sandboxView, null);
  assert.equal(store.loreWikiOpen, false);
  delete window.requestAnimationFrame;
  store.destroy();
}

// ---- Location capture and restore: home, settings, project and plugin locations --------------------------------------------
{
  window.requestAnimationFrame = (callback) => callback();
  const fixture = createFixture();
  const { store, state, calls } = fixture;
  state.ready = true;
  state.projectInfo = { root: "/project" };
  state.pluginItems = {
    "p:v": { kind: "plugin", plugin: { id: "p" }, view: { id: "v" }, key: "p:v", renderer: "webview" },
    "h:hv": { kind: "plugin", plugin: { id: "h" }, view: { id: "hv" }, key: "h:hv", renderer: "host" },
  };
  await store.switchSection("lore");
  await store.selectEntity(state.entities[1], false);
  timers.clear();
  const workspace = plain(store.currentShellLocation());

  // Settings and the project center go through the page's own openers, which set the location flags.
  assert.equal(await store.restoreShellLocation({ kind: "settings", section: "ai" }), true);
  assert.deepEqual(plain(store.currentShellLocation()), { kind: "settings", section: "ai" });
  assert.equal(await store.restoreShellLocation({ kind: "project", section: "fields" }), true);
  assert.deepEqual(plain(store.currentShellLocation()), { kind: "project", section: "fields" });
  assert.deepEqual(
    calls.filter(([name]) => name === "openSettings" || name === "openProjectCenter"),
    [
      ["openSettings", "ai"],
      ["openProjectCenter", "fields"],
    ],
  );
  // Home, which first closes the settings surface.
  calls.length = 0;
  assert.equal(await store.restoreShellLocation({ kind: "home" }), true);
  assert.deepEqual(plain(store.currentShellLocation()), { kind: "home" });
  assert.ok(
    calls.some(([name]) => name === "clearGlobalQuery"),
    "going home clears the search box",
  );

  // A webview plugin location, with its entry and scroll.
  const element = { scrollTop: 0 };
  store.specializedSurfaceElement = element;
  const pluginLocation = {
    kind: "plugin",
    key: "p:v",
    section: "lore",
    entityId: "b",
    surfaceScrollTop: 55,
    moduleState: null,
  };
  calls.length = 0;
  assert.equal(await store.restoreShellLocation(pluginLocation), true);
  assert.equal(store.sandboxView.plugin.id, "p");
  assert.equal(store.sandboxView.renderer, "webview");
  assert.equal(store.selected?.id, "b");
  assert.equal(store.specializedSurfaceKey(), "plugin:p:v");
  assert.equal(store.specializedSurfaceElement.scrollTop, 55, "the surface scroll is restored");
  assert.deepEqual(plain(store.currentShellLocation()), plain(pluginLocation));
  assert.equal(store.projectHomeOpen, false);

  // A host surface.
  store.specializedSurfaceElement = { scrollTop: 0 };
  const hostLocation = { ...pluginLocation, key: "h:hv", surfaceScrollTop: 8 };
  delete hostLocation.moduleState;
  assert.equal(await store.restoreShellLocation(hostLocation), true);
  assert.equal(store.hostView.plugin.id, "h");
  assert.equal(store.sandboxView, null, "leaving the webview surface for a host surface clears it");
  assert.deepEqual(plain(store.currentShellLocation()), plain(hostLocation));

  // A plugin that is gone: nothing changes, not even the restore flag.
  calls.length = 0;
  assert.equal(await store.restoreShellLocation({ ...pluginLocation, key: "gone:view" }), false);
  assert.deepEqual(calls, [], "an unavailable plugin location is refused before anything runs");
  assert.equal(store.hostView.plugin.id, "h");

  // Back to the workspace location captured at the start.
  assert.equal(await store.restoreShellLocation(workspace), true);
  assert.equal(store.hostView, null);
  assert.deepEqual(plain(store.currentShellLocation()), workspace);
  delete window.requestAnimationFrame;
  store.destroy();
}

// ---- switchSection: the leave sequence and a refused leave --------------------------------------------------------------------
{
  const names = (calls) => calls.map(([name]) => name);
  const setup = async () => {
    const fixture = createFixture();
    fixture.state.ready = true;
    fixture.state.projectInfo = { root: "/project" };
    await fixture.store.switchSection("language");
    await openEntry(fixture);
    fixture.store.collectionQuery.textSearch = "kept";
    fixture.store.sandboxView = { plugin: { id: "p" }, view: { id: "v" }, renderer: "webview" };
    fixture.calls.length = 0;
    return fixture;
  };

  // Every guard passes: flush, then the Language webview, then settings, then the plugin surface, then history.
  {
    const fixture = await setup();
    const { store, calls } = fixture;
    store.updateDocumentBody("edited");
    store.cancelAutoSave();
    calls.length = 0;
    await store.switchSection("timeline");
    assert.deepEqual(
      names(calls).filter((name) =>
        [
          "flushWritingWebview",
          "canLeaveLanguageSection",
          "dismissSettings",
          "resolveDirtyMapSession",
          "closePluginWebview",
          "recordShellDeparture",
        ].includes(name),
      ),
      [
        "flushWritingWebview",
        "canLeaveLanguageSection",
        "dismissSettings",
        "resolveDirtyMapSession",
        "closePluginWebview",
        "recordShellDeparture",
      ],
      "autosave, the Language guard, settings, the plugin surface, then the departure is recorded",
    );
    assert.equal(fixture.concurrency.saves.length, 1, "the edit was saved before anything was left");
    const departure = calls.find(([name]) => name === "recordShellDeparture")[1];
    assert.equal(departure.kind, "plugin", "the departure is the location that was left");
    assert.equal(store.section, "timeline");
    assert.equal(store.hostView, null);
    assert.equal(store.sandboxView, null);
    assert.deepEqual(
      calls.find(([name]) => name === "closePluginWebview"),
      ["closePluginWebview", "p", "shown"],
    );
    assert.equal(store.selected, null, "a new section clears the selection");
    assert.equal(store.collectionQuery.textSearch, "", "and the search");
    store.destroy();
  }

  // Each guard can refuse, and a refusal changes nothing after it.
  const refusals = [
    [
      "a failed save",
      async (fixture) => {
        fixture.project.saveEntry = async () => {
          throw new Error("disk full");
        };
        fixture.store.updateDocumentBody("edited");
        fixture.store.cancelAutoSave();
      },
      ["flushWritingWebview"],
    ],
    [
      "the Language guard",
      async (fixture) => {
        fixture.store.canLeaveLanguageSection = async () => {
          fixture.calls.push(["canLeaveLanguageSection"]);
          return false;
        };
      },
      ["flushWritingWebview", "canLeaveLanguageSection"],
    ],
    [
      "the settings guard",
      async (fixture) => {
        fixture.ctx.dismissSettings = async () => {
          fixture.calls.push(["dismissSettings"]);
          return false;
        };
      },
      ["flushWritingWebview", "canLeaveLanguageSection", "dismissSettings"],
    ],
    [
      "the map session guard",
      async (fixture) => {
        fixture.store.resolveDirtyMapSession = async () => {
          fixture.calls.push(["resolveDirtyMapSession"]);
          return false;
        };
      },
      ["flushWritingWebview", "canLeaveLanguageSection", "dismissSettings", "resolveDirtyMapSession"],
    ],
  ];
  for (const [label, refuse, expectedCalls] of refusals) {
    const fixture = await setup();
    const { store, calls } = fixture;
    await refuse(fixture);
    calls.length = 0;
    await store.switchSection("timeline");
    assert.deepEqual(
      names(calls).filter((name) => name !== "setError" && name !== "upsertEntityInCache"),
      expectedCalls,
      `${label} stops the sequence at its step`,
    );
    assert.equal(store.section, "language", `${label} leaves the section`);
    assert.equal(store.selected?.id, "a", `${label} keeps the entry`);
    assert.equal(store.collectionQuery.textSearch, "kept", `${label} keeps the search`);
    assert.equal(store.sandboxView?.plugin.id, "p", `${label} keeps the plugin surface`);
    assert.equal(store.projectHomeOpen, false, `${label} stays off the home page`);
    assert.ok(!names(calls).includes("recordShellDeparture"), `${label} records no departure`);
    assert.ok(!names(calls).includes("closePluginWebview"), `${label} closes no webview`);
    store.cancelAutoSave();
    store.destroy();
  }

  // Switching to the section already open is a no-op that does not even ask the guards (after the flush).
  {
    const fixture = await setup();
    fixture.store.sandboxView = null;
    fixture.calls.length = 0;
    await fixture.store.switchSection("language");
    assert.deepEqual(names(fixture.calls), ["flushWritingWebview"], "the same section only flushes");
    assert.equal(fixture.store.selected?.id, "a");
    fixture.store.destroy();
  }
}

// ---- Writing and Language bridges -------------------------------------------------------------------------------
{
  const fixture = createFixture();
  const { store } = fixture;
  assert.equal(await store.flushWritingWebview(), false, "a webview that is not mounted has nothing to flush");
  store.writingWebview.mounted = true;
  assert.equal(await store.flushWritingWebview(), false, "a webview that is not ready has nothing to flush");
  store.writingWebview.ready = true;
  assert.equal(store.writingLoad, null);
  assert.equal(await store.flushWritingWebview(), false, "a ready webview with no load has nothing to flush");
  store.destroy();
}
{
  const fixture = createFixture();
  const { store } = fixture;
  const posts = [];
  fixture.project.postPluginWebviewMessage = async () => {
    posts.push("post");
    throw new Error("gone");
  };
  store.languageWebview.mounted = true;
  store.languageWebview.ready = true;
  store.section = "lore";
  assert.equal(await store.canLeaveLanguageSection(), true, "outside Language the guard allows the leave");
  assert.equal(posts.length, 0, "outside Language the guard does not post");
  store.section = "language";
  assert.equal(await store.canLeaveLanguageSection(), false, "a failed post cannot approve a departure");
  assert.equal(posts.length, 1);
  let pendingRequest;
  fixture.project.postPluginWebviewMessage = async (_plugin, _instance, message) => {
    pendingRequest = message.requestId;
    store.handleLanguageStateEvent({ kind: "leave-pending", requestId: pendingRequest });
  };
  store.setPanelWidth(610);
  store.layoutMode = "browse";
  assert.equal(store.layout.covered, true);
  const leave = store.canLeaveLanguageSection();
  assert.equal(store.layout.covered, false, "the list cannot cover a native confirmation");
  assert.equal(store.languageLeavePending, true, "a folded Language pane must expose a pending prompt");
  store.handleLanguageStateEvent({ kind: "leave-reply", requestId: pendingRequest, allowed: false });
  assert.equal(await leave, false);
  assert.equal(store.languageLeavePending, false, "a refused leave ends the temporary reveal");
  assert.equal(store.layout.covered, true, "the list returns after the decision");
  store.destroy();
}
{
  const fixture = createFixture();
  const { store } = fixture;
  await openEntry(fixture);
  fixture.ctx.writingWebviewShown = true;
  const loads = [];
  const details = [];
  fixture.project.postPluginWebviewMessage = async (_, instance, message) => {
    if (message.type === "writing.details") details.push(message);
    if (message.type === "writing.load") {
      loads.push(message);
      if (loads.length === 1) throw Error("lost IPC");
    } else if (message.type === "writing.flush") {
      store.handleWritingStateEvent({ kind: "flush-reply", requestId: message.requestId, draft: null });
    }
  };
  const detach = store.trackWritingMount();
  store.handleWritingStateEvent({ kind: "ready" });
  flushSync();
  await tick();
  assert.equal(loads.length, 1);
  assert.equal(store.writingLoadStatus, "retry");
  assert.equal(await store.confirmWritingEdits(), false, "a disconnected ready child cannot authorize close");
  assert.equal(await store.flushAutoSave(), false, "direct navigation also waits for reconnection");
  fireTimers();
  await tick();
  assert.equal(loads.length, 2);
  assert.equal(store.writingLoadStatus, "sent");
  assert.equal(store.writingLoad.token, loads[1].token);
  store.setPanelWidth(760);
  const toggle = { kind: "request-details", source: "button", entityId: loads[1].entityId, token: loads[1].token };
  store.handleWritingStateEvent({ ...toggle, token: "stale" });
  store.handleWritingStateEvent({ ...toggle, entityId: "another" });
  assert.equal(store.openPanel, null, "only the current Writing load can open Details");
  store.handleWritingStateEvent(toggle);
  flushSync();
  assert.equal(store.layout.covered, true);
  assert.deepEqual(details.at(-1), { type: "writing.details", token: toggle.token, open: true });
  store.handleWritingStateEvent(toggle);
  assert.equal(store.openPanel, "inspector", "the covered webview cannot change panes");
  store.togglePanel("inspector");
  flushSync();
  assert.deepEqual(details.at(-1), { type: "writing.details", token: toggle.token, open: false });
  store.setPanelWidth(761);
  store.handleWritingStateEvent(toggle);
  assert.equal(store.openPanel, "inspector");
  store.handleWritingStateEvent({ ...toggle, source: "escape" });
  assert.equal(store.openPanel, null, "Escape from the visible editor closes the temporary pane");
  store.setPanelWidth(1181);
  const saved = store.layout.inspector;
  store.handleWritingStateEvent({ ...toggle, source: "escape" });
  assert.equal(store.layout.inspector, saved, "Escape cannot change a saved wide preference");
  assert.equal(loads.length, 2, "opening and closing Details preserves the mounted editor");
  assert.equal(await store.enqueueWritingDraft({ ...store.writingLoad, text: "after retry" }), true);
  assert.equal(await store.confirmWritingEdits(), true);
  assert.equal(fixture.state.storedDocuments.a, "after retry");
  loads.length = 0;
  store.handleWritingStateEvent({ kind: "ready" });
  flushSync();
  await tick();
  assert.equal(store.writingLoadStatus, "retry");
  detach();
  fireTimers();
  await tick();
  assert.equal(loads.length, 1, "a detached editor cannot retry into its replacement");

  // The same selection key can be adopted again before the old IPC settles.
  const delayed = deferred();
  fixture.project.postPluginWebviewMessage = async (_, instance, message) => {
    if (message.type === "writing.flush") {
      store.handleWritingStateEvent({ kind: "flush-reply", requestId: message.requestId, draft: null });
      return;
    }
    if (message.type !== "writing.load") return;
    loads.push(message);
    if (loads.length === 2) await delayed.promise;
  };
  const release = store.trackWritingMount();
  store.handleWritingStateEvent({ kind: "ready" });
  flushSync();
  assert.equal(store.writingLoadStatus, "posting");
  assert.equal(await store.confirmWritingEdits(), false);
  release();
  const replacement = store.trackWritingMount();
  store.handleWritingStateEvent({ kind: "ready" });
  flushSync();
  await tick();
  delayed.reject(Error("old attachment"));
  await tick();
  fireTimers();
  assert.equal(loads.length, 3);
  assert.equal(store.writingLoadStatus, "sent");
  assert.equal(store.writingLoad.token, loads[2].token);
  const editedRevision = store.loadedDocumentRevision;
  store.loadedDocumentRevision = "another writer";
  const originalFlush = store.flushWritingWebview;
  store.flushWritingWebview = async () => undefined;
  await store.postWritingLoad("a", store.writingLoadKey);
  assert.equal(store.writingLoadStatus, "retry");
  assert.equal(await store.enqueueWritingDraft({ ...store.writingLoad, text: "late text" }), true);
  assert.equal(store.loadedDocumentRevision, editedRevision, "late text keeps the revision the author edited");
  store.flushWritingWebview = originalFlush;
  await store.postWritingLoad("a", store.writingLoadKey);
  assert.equal(store.writingLoadStatus, "sent");
  assert.equal(loads.length, 3, "a retry cannot reload over the newly arrived draft");
  assert.equal(await store.flushAutoSave(), true);
  const oldFlush = deferred();
  store.flushWritingWebview = () => oldFlush.promise;
  const reload = store.postWritingLoad("a", store.writingLoadKey);
  replacement();
  const finalMount = store.trackWritingMount();
  store.handleWritingStateEvent({ kind: "ready" });
  flushSync();
  await tick();
  oldFlush.resolve(false);
  await reload;
  assert.equal(loads.length, 4, "a late flush cannot post a load to the replacement");
  assert.equal(store.writingLoad.token, loads[3].token);
  finalMount();
  store.destroy();
}
{
  const fixture = createFixture();
  const { store } = fixture;
  const firstWriting = store.trackWritingMount();
  const secondWriting = store.trackWritingMount();
  assert.equal(store.writingWebview.mounted, true);
  assert.equal(store.writingWebview.ready, false);
  firstWriting();
  assert.equal(store.writingWebview.mounted, true, "a stale Writing cleanup leaves the new mount mounted");
  assert.equal(store.writingWebview.ready, false, "a stale Writing cleanup leaves the new mount's ready flag");
  assert.equal(store.writingLoad, null, "a stale Writing cleanup leaves the new mount's load");
  secondWriting();
  assert.equal(store.writingWebview.mounted, false, "the current Writing cleanup still clears the mount");

  const firstLanguage = store.trackLanguageMount();
  const secondLanguage = store.trackLanguageMount();
  assert.equal(store.languageWebview.mounted, true);
  assert.equal(store.languageWebview.ready, false);
  assert.equal(store.languagePaneRequest, null);
  firstLanguage();
  assert.equal(store.languageWebview.mounted, true, "a stale Language cleanup leaves the new mount mounted");
  assert.equal(store.languageWebview.ready, false, "a stale Language cleanup leaves the new mount's ready flag");
  secondLanguage();
  assert.equal(store.languageWebview.mounted, false, "the current Language cleanup still clears the mount");
  store.destroy();
}
{
  const fixture = createFixture();
  const { store } = fixture;
  await openEntry(fixture);
  store.writingLoad = { entityId: "a", token: "current" };
  store.documentBody = "body a";
  assert.equal(
    await store.applyWritingDraft({ entityId: "a", token: "stale", text: "from before the reload" }),
    false,
    "a draft with a stale token is ignored",
  );
  assert.equal(store.documentBody, "body a");
  assert.equal(store.hasUnsavedChanges, false);
  assert.equal(
    await store.applyWritingDraft({ entityId: "b", token: "current", text: "another entry" }),
    false,
    "a draft for another entry is ignored",
  );
  assert.equal(store.documentBody, "body a");
  store.destroy();
}
{
  // The default instance is the tab on screen at the call, not the tab that was current when the store was built.
  const fixture = createFixture();
  const posts = [];
  fixture.project.postPluginWebviewMessage = async (_pluginId, instanceId) => {
    posts.push(instanceId);
  };
  fixture.ctx.shownWebviewInstance = "later-tab";
  await fixture.store.postWritingMessage({ type: "writing.editable", editable: false });
  assert.deepEqual(posts, ["later-tab"]);
  fixture.store.destroy();
}

// ---- Map session and selection AI --------------------------------------------------------------------------------
{
  const worldMap = () => entity("m", { entity_type: "daena.maps:world-map" });
  const openMap = (store) => {
    store.selected = worldMap();
    store.sandboxView = { renderer: "maps" };
    store.mapsEditorMode = "vector";
    store.mapSaveStates = { m: { status: "dirty", detail: null } };
  };

  // No map open: allow the leave, and do not ask.
  {
    const fixture = createFixture();
    const asked = [];
    fixture.ctx.confirmDialog = async (dialog) => {
      asked.push(dialog.title);
      return false;
    };
    assert.equal(await fixture.store.resolveDirtyMapSession(), true);
    assert.deepEqual(asked, []);
    fixture.store.destroy();
  }

  // A new canvas has no entity until save. Changing its selection on first
  // save must neither lose the draft nor invalidate the departure guard.
  {
    const { store, ctx } = createFixture();
    ctx.mapsNavigationItem = () => ({ renderer: "maps", plugin: { id: "daena.maps" }, view: { id: "maps" } });
    await store.createMap("canvas");
    assert.equal(store.mapsEditorMode, "canvas");
    assert.equal(store.selected, null);
    let dirty = true;
    const targets = [];
    store.vectorSession.registerNativeVectorSession({
      hasFrame: (id) => id === "port",
      focusFrame: async (request) => targets.push(request),
      isDirty: () => dirty,
      changes: () => "New maps · Port, Coast",
      save: async () => {
        store.selected = entity("board", { entity_type: "daena.maps:canvas" });
        dirty = false;
      },
      teardown: () => {},
    });
    await store.handleMapsNavigation({ mapEntityId: "port", featureId: "harbor" });
    await store.handleMapsNavigation({ mapEntityId: "port", linkId: "lighthouse" });
    assert.deepEqual(targets, [
      { mapEntityId: "port", featureId: "harbor" },
      { mapEntityId: "port", linkId: "lighthouse" },
    ]);
    assert.equal(store.hasMapFrame("elsewhere"), false);
    assert.equal(store.hasDirtyMap(), true);
    ctx.saveDiscardDialog = async (_, message) => {
      assert.match(message, /Port, Coast/);
      return null;
    };
    assert.equal(await store.leavePluginView(), false);
    ctx.saveDiscardDialog = async () => "save";
    assert.equal(await store.leavePluginView(), true);
    await store.openSelectedMapEditor();
    assert.equal(store.mapsEditorMode, "canvas");
    assert.equal(store.mapsEditorKey, "board");
    assert.equal(store.mapSurfaceOpen, true);
    store.destroy();
  }

  // Physical previews have no entity. Only a confirmed discard of the same preview may leave.
  {
    const { store, ctx } = createFixture();
    const draft = { preview: "first", creating: false };
    store.physicalDraft = () => draft;
    assert.equal(store.hasDirtyMap(), true);
    ctx.confirmDialog = async (dialog) => {
      assert.equal(dialog.confirmLabel, "Discard preview");
      return false;
    };
    assert.equal(await store.resolveDirtyMapSession(), false);
    ctx.confirmDialog = async () => true;
    const leaving = store.resolveDirtyMapSession();
    draft.preview = "replacement";
    assert.equal(await leaving, false);
    assert.equal(await store.resolveDirtyMapSession(), true);
    draft.creating = true;
    assert.equal(await store.resolveDirtyMapSession(), false);
    store.destroy();
  }

  for (const mode of ["vector", "image"]) {
    const { store, ctx } = createFixture();
    store.section = "maps";
    store.selected = worldMap();
    openMap(store);
    let prompts = 0;
    ctx.saveDiscardDialog = async () => {
      prompts++;
      return "discard";
    };
    assert.equal(await store.leavePluginView(), true);
    assert.equal(prompts, 1);
    const id = store.currentMapId();
    assert.ok(id);
    ctx.mapsNavigationItem = () => ({ renderer: "maps", plugin: { id: "daena.maps" }, view: { id: "maps" } });
    await store.createMap(mode);
    assert.match(store.mapsEditorKey, /^draft-/);
    await store.leavePluginView();
    assert.equal(prompts, 1, "canceling an import after discard must not ask twice");
    assert.equal(store.currentMapId(), id);
    store.destroy();
  }

  // Quick Open and location picking must ask before changing the keyed editor.
  {
    const { store, ctx, project } = createFixture();
    const item = { renderer: "maps", plugin: { id: "daena.maps" }, view: { id: "maps" } };
    store.section = "maps";
    store.sandboxView = item;
    store.mapsEditorMode = "physical";
    store.mapsEditorKey = "draft";
    store.physicalDraft = () => ({ preview: "first", creating: false });
    project.getEntity = async () => worldMap();
    ctx.mapsNavigationItem = () => item;
    let prompts = 0;
    ctx.confirmDialog = async () => {
      prompts++;
      return false;
    };
    assert.equal(await store.ensureMapEditorOpen("m"), false);
    await store.beginMapPick({ mapEntityId: "m", kind: "rebind" });
    assert.equal(prompts, 2);
    assert.equal(store.mapPickPending, null);
    assert.equal(store.mapsEditorMode, "physical");
    assert.equal(store.mapsEditorKey, "draft");
    assert.equal(store.selected, null);
    store.destroy();
  }

  // A single choice protects completed edits. A cancelled or failed save keeps the editor open.
  {
    const { store, ctx } = createFixture();
    openMap(store);
    let calls = 0;
    let saves = 0;
    store.vectorSession.registerNativeVectorSession({
      isDirty: () => true,
      save: async () => {
        saves++;
      },
      teardown() {},
    });
    ctx.confirmDialog = async () => assert.fail("no second confirmation");
    for (const choice of [null, "discard", "save"]) {
      ctx.saveDiscardDialog = async (title) => {
        calls++;
        assert.match(title, /Save changes/);
        return choice;
      };
      assert.equal(await store.resolveDirtyMapSession(), choice === "discard");
    }
    assert.equal(calls, 3);
    assert.equal(saves, 1);
    store.destroy();
  }

  // An unfinished shape cannot be saved by itself or silently discarded.
  {
    const { store, ctx } = createFixture();
    openMap(store);
    store.mapSaveStates = {};
    store.vectorSession.registerNativeVectorSession({
      isDirty: () => false,
      pendingTask: () => "unfinished shape",
      save: async () => assert.fail("no finished edits"),
      teardown() {},
    });
    assert.ok(store.hasDirtyMap());
    ctx.confirmDialog = async ({ message }) => {
      assert.match(message, /unfinished shape/);
      return false;
    };
    assert.equal(await store.resolveDirtyMapSession(), false);
    ctx.confirmDialog = async () => true;
    assert.equal(await store.resolveDirtyMapSession(), true);
    store.destroy();
  }

  // Dirty map, and the user saves. save() clears the dirty flag the way the editor's maps-state event does
  // while the native session saves. This function itself does not clear mapSaveStates.
  {
    const fixture = createFixture();
    const { store } = fixture;
    openMap(store);
    const saves = [];
    let dirty = true;
    fixture.ctx.saveDiscardDialog = async () => "save";
    store.vectorSession.registerNativeVectorSession({
      save: async () => {
        saves.push("save");
        dirty = false;
        store.mapSaveStates = { m: { status: "saved", detail: null } };
      },
      isDirty: () => dirty,
      teardown: () => {},
    });
    assert.equal(await store.resolveDirtyMapSession(), true);
    assert.deepEqual(saves, ["save"]);
    store.destroy();
  }

  // Returning to a map already in use keeps its native session and unsaved edits.
  {
    const { store, ctx, project } = createFixture();
    openMap(store);
    store.mapsEditorKey = "m";
    const original = {
      id: "same-link",
      mapEntityId: "m",
      label: "Port",
      role: "harbor",
      validity: { from: null, to: null },
    };
    project.listMapPins = async () => [{ id: original.id, entityId: "town" }];
    project.listMapLocations = async () => [original];
    project.getEntity = async () => entity("town");
    const writes = [];
    const refreshed = [];
    ctx.mapLocationSaved = (id) => refreshed.push(id);
    project.upsertMapLocation = async (id, location) => writes.push({ id, location });
    ctx.saveDiscardDialog = async () => assert.fail("same map should not be torn down");
    let allowed = false;
    let refreshes = 0;
    store.vectorSession.registerNativeVectorSession({
      isDirty: () => true,
      preparePick: async () => allowed,
      refreshPins: async () => {
        refreshes++;
      },
      save: () => assert.fail("navigation should not save the map"),
      teardown: () => assert.fail("navigation should keep the active editor"),
    });
    await store.handleMapsNavigation({ mapEntityId: "m", linkId: original.id });
    assert.equal(store.mapFocusLinkId, original.id);
    await store.repairMapLink(original.id);
    assert.equal(store.mapPickPending, null);
    allowed = true;
    await store.repairMapLink(original.id);
    assert.match(store.mapPickNotice, /Rebind/);
    store.cancelMapPick();
    const anchor = { kind: "point", point: [0.9, 0.2] };
    await store.applyMapPick(anchor);
    assert.deepEqual(writes, []);
    await store.repairMapLink(original.id);
    await Promise.all([store.applyMapPick(anchor), store.applyMapPick(anchor)]);
    assert.deepEqual(writes, [{ id: "town", location: { ...original, anchor } }]);
    assert.equal(refreshes, 2);
    assert.deepEqual(refreshed, ["town"]);
    const delayed = deferred();
    store.vectorSession.current.refreshPins = () => delayed.promise;
    const stale = store.handleMapsNavigation({ mapEntityId: "m", linkId: "old" });
    await store.focusMapTarget("m", { featureId: "new" });
    delayed.resolve();
    await stale;
    assert.equal(store.mapFocusLinkId, null);
    assert.equal(store.mapFocusFeatureId, "new");
    // A late lookup for a different map must not replace the pane after a newer target won.
    const oldMap = deferred();
    project.getEntity = () => oldMap.promise;
    const opening = store.handleMapsNavigation({ mapEntityId: "old", linkId: "old-pin" });
    await store.focusMapTarget("m", { featureId: "newer" });
    oldMap.resolve({ ...worldMap(), id: "old" });
    await opening;
    assert.equal(store.mapFocusFeatureId, "newer");
    project.getEntity = async () => entity("town");
    await store.repairMapLink(original.id);
    ctx.confirmDialog = async () => false;
    await store.focusMapTarget("m", { featureId: "interrupted" });
    assert.equal(store.mapFocusFeatureId, null);
    assert.equal(store.mapPickPending.location.id, original.id);
    const feature = { kind: "provider-feature", featureId: "new-region" };
    await store.applyMapPick(feature);
    assert.equal(writes.length, 1);
    ctx.confirmDialog = async () => true;
    store.vectorSession.current.save = async () => {};
    await store.applyMapPick(feature);
    assert.equal(writes.length, 1, "a failed save must not link an unsaved feature");
    assert.ok(store.mapPickPending);
    // Re-read metadata, and never recreate a location removed in another pane.
    const renamed = { ...original, label: "New port" };
    project.listMapLocations = async () => [renamed];
    store.vectorSession.current.refreshPins = async () => {};
    await store.applyMapPick(anchor);
    assert.deepEqual(writes[1].location, { ...renamed, anchor });
    await store.repairMapLink(original.id);
    project.listMapLocations = async () => [];
    await store.applyMapPick(anchor);
    assert.equal(store.mapPickPending, null);
    assert.equal(writes.length, 2);
    assert.ok(store.hasDirtyMap());
    assert.ok(store.isEditingMap("m"));
    store.destroy();
  }

  // A selection event for another map does not change the selection.
  {
    const fixture = createFixture();
    const { store } = fixture;
    store.selected = worldMap();
    store.handleMapsSelection({ mapEntityId: "other", anchor: { kind: "point" } });
    assert.equal(store.mapSelection, null);
    store.handleMapsSelection({ mapEntityId: "m", anchor: { kind: "point" } });
    assert.deepEqual(store.mapSelection, { kind: "point" });
    store.destroy();
  }

  // Drive the real field request, review and acceptance path with concurrent changes.
  async function reviewFields(targets = ["b"]) {
    const f = createFixture();
    const { store, ctx, project, state } = f;
    state.projectInfo = { root: "/project", aiEnabled: true };
    state.entities = [entity("a", { revision: "source-1" }), entity("b", { revision: "target-1" })];
    if (targets.includes("c")) state.entities.push(entity("c", { revision: "target-2" }));
    store.selected = state.entities[0];
    store.documentBody = "body a";
    store.loadedDocumentRevision = "r1";
    const definitions = [
      { key: "rank", type: "enum", options: ["captain"], label: "Rank" },
      {
        key: "ally",
        type: "relationship",
        relationshipType: "knows",
        targetEntityTypes: ["daena.lore:character"],
        label: "Ally",
      },
    ];
    ctx.aiProvider = { name: "Test", endpoint: "local", model: "chat" };
    ctx.definitions = () => definitions;
    ctx.emptyInspectorDefinitions = () => definitions;
    ctx.contextOwningRelationshipType = () => ({
      relationships: {
        create: async (input, options) => {
          f.calls.push(["create", input, options]);
          return { id: "link", ...input, revision: "rel-1" };
        },
      },
    });
    project.listRelationships = async () => [];
    project.aiGenerateStructured = async () => "request";
    project.aiPollText = async () => [
      {
        sequence: 1,
        requestId: "request",
        phase: "completed",
        evidence: { sources: [], excerpts: [], omitted: 2, hybrid: false, lexicalFallback: true },
        output: JSON.stringify({ suggestions: { rank: { value: "captain" }, ally: { values: targets } } }),
      },
    ];
    await store.fillAiFields();
    assert.deepEqual(Object.keys(store.aiFieldSuggestions), ["rank", "ally"]);
    assert.equal(store.aiFieldEvidence.omitted, 2);
    return { ...f, definitions };
  }
  {
    const { store, project } = await reviewFields();
    for (const [error, expected] of [
      ["RemoteContextDenied", /Allow remote provider/],
      ["InvalidProviderResponse", /invalid response/],
      ["OutputValidationFailed", /format/],
    ]) {
      project.aiPollText = async () => [{ requestId: "request", sequence: 1, phase: "failed", error }];
      await store.fillAiFields();
      assert.equal(store.aiFieldFillOpen, true);
      assert.match(store.aiFieldError, expected);
      assert.deepEqual(Object.keys(store.aiFieldSuggestions), []);
    }
    for (const output of ["{}", '{"suggestions":{}}']) {
      project.aiPollText = async () => [{ requestId: "request", sequence: 1, phase: "completed", output }];
      await store.fillAiFields();
      assert.equal(store.aiFieldFillOpen, true);
      assert.equal(Boolean(store.aiFieldError), output === "{}");
    }
    store.destroy();
  }
  for (const change of [
    "concurrent field",
    "options",
    "entry",
    "target",
    "existing link",
    "failed write",
    "tab switch",
  ]) {
    const { store, definitions, project, state, calls, concurrency, ctx } = await reviewFields();
    if (change === "concurrent field")
      project.listFields = async () => [{ namespace: "daena.lore", key: "rank", value: "author", revision: "new" }];
    if (change === "options") definitions[0].options = ["lieutenant"];
    if (change === "entry") state.entities[0].revision = "changed";
    if (change === "target") state.entities[1].entity_type = "city";
    if (change === "existing link")
      project.listRelationships = async () => [
        { id: "other", source_id: "a", target_id: "c", relationship_type: "knows" },
      ];
    if (change === "failed write")
      ctx.contextOwningRelationshipType = () => ({
        relationships: {
          create: async () => {
            throw new Error("revision conflict");
          },
        },
      });
    if (change === "tab switch")
      project.listFields = async () => {
        store.closeAiFieldFill();
        store.selected = entity("b");
        return [];
      };
    const key = ["target", "existing link", "failed write"].includes(change) ? "ally" : "rank";
    await store.acceptAiFieldSuggestion(key);
    assert.equal(concurrency.saves.length, 0, change);
    assert.equal(store.fields.rank, undefined, change);
    assert.equal(
      calls.some(([name]) => name === "create"),
      false,
      change,
    );
    if (change !== "tab switch") {
      assert.ok(store.aiFieldSuggestions[key], change);
      assert.ok(
        calls.some(([name]) => name === "setError"),
        change,
      );
    }
    store.destroy();
  }
  {
    const { store, calls, concurrency } = await reviewFields();
    await Promise.all([store.acceptAllAiFieldSuggestions(), store.acceptAllAiFieldSuggestions()]);
    assert.equal(concurrency.saves.length, 1);
    assert.equal(concurrency.saves[0].fields[0].value, "captain");
    assert.equal(calls.filter(([name]) => name === "create").length, 1);
    assert.equal(calls.find(([name]) => name === "create")[2].expectedRevision, "source-1");
    assert.equal(store.aiFieldFillOpen, false);
    assert.equal(store.aiFieldEvidence, undefined);
    store.destroy();
  }

  for (const conflict of ["concurrent link", "write rejected", "none"]) {
    const { store, ctx, project, calls, concurrency } = await reviewFields(["b", "c"]);
    const saved = [];
    project.listRelationships = async () =>
      saved.length && conflict === "concurrent link" ? [...saved, { ...saved[0], id: "other", target_id: "d" }] : saved;
    ctx.contextOwningRelationshipType = () => ({
      relationships: {
        create: async (input) => {
          if (saved.length && conflict === "write rejected") throw new Error("revision conflict");
          const id = "link-" + input.targetId;
          saved.push({
            id,
            source_id: input.sourceId,
            target_id: input.targetId,
            relationship_type: input.type,
            revision: id,
          });
          return { id, ...input, revision: id };
        },
      },
    });
    await store.acceptAllAiFieldSuggestions();
    assert.equal(concurrency.saves.length, 1);
    assert.equal(store.fields.rank, "captain");
    assert.equal(store.aiFieldSuggestions.rank, undefined);
    assert.deepEqual(
      store.relationships.map((r) => r.target_id),
      conflict === "none" ? ["b", "c"] : ["b"],
      conflict,
    );
    assert.equal(saved.length, conflict === "none" ? 2 : 1);
    assert.equal(!!store.aiFieldSuggestions.ally, conflict !== "none");
    assert.equal(
      calls.some(([action]) => action === "setError"),
      conflict !== "none",
    );
    store.destroy();
  }

  for (const mode of ["rewrite", "generate"]) {
    for (const outcome of ["success", "stale", "closed", "failed", "concurrent draft"]) {
      const fixture = createFixture();
      const { store, state, project, calls } = fixture;
      state.projectInfo = { root: "/project", aiEnabled: true };
      await openEntry(fixture);
      store.aiRewriteOpen = true;
      store.aiSourceSelection = "body a";
      store.aiMode = mode;
      fixture.ctx.listenAiStream = async () => () => {};
      project.aiPollText = async (requestId) => [{ requestId, sequence: 1, phase: "completed", output: "New prose." }];
      await store.startAiRewrite();
      let inserts = 0;
      const insert = () => {
        inserts++;
        return "New prose.";
      };
      store.editorRef = { insertAiTextAtRequest: insert, replaceAiTextWithMarkdown: insert, flushPendingChanges() {} };
      if (outcome === "stale") state.storedRevision.a = "r2";
      const write = deferred();
      const started = deferred();
      if (outcome === "failed" || outcome === "concurrent draft")
        project.saveEntry = async () => {
          started.resolve();
          return write.promise;
        };
      const accepting = store.acceptAiRewrite();
      if (outcome === "closed") store.closeAiRewrite();
      if (outcome === "failed" || outcome === "concurrent draft") {
        await started.promise;
        if (outcome === "concurrent draft") store.updateDocumentBody("Newer text");
        write.reject(new Error("save failed"));
      }
      await accepting;
      if (outcome === "closed" || outcome === "stale") {
        assert.equal(inserts, 0, mode + " " + outcome);
        assert.equal(store.documentBody, "body a");
        if (outcome === "stale") assert.match(store.aiReviewError, /entry or project changed/);
      } else {
        assert.equal(inserts, 1);
        assert.equal(store.aiRewriteOpen, false);
        assert.equal(store.documentBody, outcome === "concurrent draft" ? "Newer text" : "New prose.");
        assert.equal(store.hasUnsavedChanges, outcome !== "success");
        if (outcome === "success") assert.equal(state.storedDocuments.a, "New prose.");
      }
      store.destroy();
    }
  }

  {
    const fixture = createFixture();
    const { store, state, project } = fixture;
    state.projectInfo = { root: "/project", aiEnabled: true };
    await openEntry(fixture);
    store.aiRewriteOpen = true;
    store.aiMode = "generate";
    fixture.ctx.listenAiStream = async () => () => {};
    project.aiPollText = async (requestId) => [
      { requestId, sequence: 0, phase: "usage", output: JSON.stringify({ totalTokens: 42 }) },
      { requestId, sequence: 1, phase: "completed", output: "Draft" },
    ];
    await store.startAiRewrite();
    store.aiPreviewOutput = "My edited draft";
    store.dismissAiRewrite();
    assert.equal(store.aiRewriteOpen, true);
    assert.match(store.aiReviewError, /Choose Discard/);
    for (const phase of ["cancelled", "failed"]) {
      project.aiPollText = async (requestId) => [{ requestId, sequence: 1, phase, error: "RemoteContextDenied" }];
      await store.startAiRewrite();
      assert.equal(store.aiPreviewOutput, "My edited draft");
      assert.equal(store.aiUsage.totalTokens, 42);
      assert.ok(store.aiReviewing);
      if (phase === "failed") assert.match(store.aiReviewError, /Project → AI → Allow remote provider/);
    }
    const lateStart = deferred();
    const starting = deferred();
    project.aiGenerateText = () => {
      starting.resolve();
      return lateStart.promise;
    };
    const cancelled = [];
    project.aiCancelText = async (id) => cancelled.push(id);
    const pending = store.startAiRewrite();
    await starting.promise;
    await store.cancelAiRewrite();
    lateStart.resolve("late");
    await pending;
    assert.deepEqual(cancelled, ["late"]);
    assert.equal(store.aiPreviewOutput, "My edited draft");
    store.aiPreviewOutput = "Intro\n\n- bullet";
    await store.acceptAiRewrite();
    assert.match(store.aiReviewError, /block-level Markdown/);
    assert.equal(store.aiPreviewOutput, "Intro\n\n- bullet");
    store.destroy();
  }

  // closeAiRewrite while listenAiStream is still pending sets the start-cancelled flag.
  // A late listener is torn down immediately and never polls into another dialog.
  {
    const fixture = createFixture();
    const { store } = fixture;
    fixture.state.projectInfo = { root: "/project" };
    store.selected = entity("a");
    store.aiSourceSelection = "selected prose";
    store.aiInstruction = "Rewrite it.";
    const cancelled = [];
    fixture.project.aiCancelText = async (id) => {
      cancelled.push(id);
    };
    fixture.project.aiGenerateText = async () => "req-1";
    const polls = [];
    fixture.project.aiPollText = async (id) => {
      polls.push(id);
      return [];
    };
    let releaseListen;
    let markListening;
    const listening = new Promise((resolve) => {
      markListening = resolve;
    });
    let unlistenCalls = 0;
    const unlisten = () => {
      unlistenCalls += 1;
    };
    const heard = [];
    fixture.ctx.listenAiStream = (requestId) => {
      heard.push(requestId);
      markListening();
      return new Promise((resolve) => {
        releaseListen = () => resolve(unlisten);
      });
    };
    const pending = store.startAiRewrite();
    const reached = await Promise.race([listening.then(() => "listen"), pending.then(() => "done")]);
    assert.equal(reached, "listen");
    assert.equal(store.aiRequestId, "req-1");
    assert.equal(store.aiStartCancelled, false);
    store.closeAiRewrite();
    assert.equal(store.aiStartCancelled, true);
    assert.equal(unlistenCalls, 0);
    releaseListen();
    await pending;
    assert.equal(unlistenCalls, 1);
    assert.equal(store.aiUnlisten, null);
    assert.deepEqual(heard, ["req-1"]);
    assert.deepEqual(cancelled, ["req-1"]);
    assert.deepEqual(polls, [], "no poll after discard");
    store.destroy();
  }

  // Drops an out-of-order sequence, and an event whose entity is no longer selected.
  // A stale request id is a different `ai-stream:<requestId>` channel: listenAiStream receives the
  // id, and the handler does not compare payload.requestId.
  {
    const fixture = createFixture();
    const { store } = fixture;
    store.selected = entity("a");
    store.aiSourceEntityId = "a";
    const event = (sequence, delta, requestId = "req-1") => ({
      sequence,
      requestId,
      phase: "delta",
      delta,
      output: null,
      error: null,
    });
    store.handleAiEvent(event(1, "hi"));
    assert.equal(store.aiStreamText, "hi");
    assert.equal(store.aiLastSequence, 1);
    store.handleAiEvent(event(1, "NO"));
    store.handleAiEvent(event(0, "NO"));
    assert.equal(store.aiStreamText, "hi", "an old or equal sequence is dropped");
    assert.equal(store.aiLastSequence, 1);
    store.selected = entity("b");
    store.handleAiEvent(event(2, "NO"));
    assert.equal(store.aiStreamText, "hi", "an event for an entity that is no longer selected is dropped");
    assert.equal(store.aiLastSequence, 1);
    store.destroy();
  }

  // The rewrite dialog and a running generation both block Writing edits.
  {
    const { store } = createFixture();
    assert.equal(store.writingEditable, true);
    store.aiRewriteOpen = true;
    flushSync();
    assert.equal(store.writingEditable, false);
    store.aiRewriteOpen = false;
    store.aiBusy = true;
    flushSync();
    assert.equal(store.writingEditable, false);
    store.aiBusy = false;
    flushSync();
    assert.equal(store.writingEditable, true);
    store.destroy();
  }
}

// ---- Teardown ---------------------------------------------------------------------------------------------------
{
  const { store } = createFixture();
  store.destroy();
  assert.doesNotThrow(() => store.destroy(), "destroying twice is harmless");
}

// Two live groups, including a folded/background group, participate in the same transition.
{
  const { LocationGroups } = await import("../src/lib/location/location-groups.ts");
  const { shellHistoryBack, shellHistoryForward } = await import("../src/lib/navigation/history.ts");
  const {
    createTabsState,
    TAB_GROUP_LIMIT,
    reopenClosedTab,
    pruneTabs,
    activateTab,
    duplicateTab,
    openTab,
    focusGroup,
    moveTabToGroup,
    closeTab,
    findTab,
    activeTab,
    serializeTabsState,
    parseTabsState,
  } = await import("../src/lib/navigation/tabs.ts");
  const home = (id) => ({ id, title: id, icon: { kind: "home" }, location: { kind: "home" } });
  let tabs = createTabsState(home("a"), "main", 1);
  tabs = openTab(tabs, home("b"), 2);
  tabs = moveTabToGroup(tabs, "b", "new-right", 3);
  const fixtures = new Map();
  let canLeaveSettings = async () => true;
  const groups = new LocationGroups({
    read: () => tabs,
    write: (state) => {
      tabs = state;
    },
    create: (id) => {
      const f = createFixture({ keepStorage: true });
      f.state.ready = true;
      fixtures.set(id, f);
      Object.defineProperty(f.ctx, "shownWebviewInstance", {
        get: () => tabs.groups.find((group) => group.id === id)?.activeTabId,
      });
      f.ctx.recordShellDeparture = (location) => groups.record(f.store, location);
      f.ctx.redirectEntry = (entityId) => groups.redirectEntry(f.store, entityId);
      f.ctx.entrySaved = (entityId) => groups.entrySaved(f.store, entityId);
      return f.store;
    },
    presentation: (store) => ({ title: store.selected?.name ?? "Home", icon: { kind: "home" } }),
    canLeaveSettings: (store) => canLeaveSettings(store),
    hideWebviews: async () => true,
  });
  // Duplicate must snapshot the live editor before the debounce, respect a
  // cancelled leave and restore the copy without disturbing the other side.
  {
    const initial = tabs;
    const [source, peer] = groups.all();
    const main = fixtures.get("main");
    source.projectHomeOpen = false;
    await openEntry(main);
    groups.setHistory(source, { back: [{ kind: "home" }], forward: [{ kind: "settings", section: "general" }] });
    const before = tabs;
    const history = plain(groups.tab(source).history);
    const copy = (state) => duplicateTab(state, "a", "copied", 100);
    const save = source.flushAutoSave;
    const savePeer = peer.flushAutoSave;
    source.flushAutoSave = async () => false;
    peer.flushAutoSave = async () => assert.fail("duplicating on the left must not leave the right editor");
    assert.equal(await groups.apply(copy), false);
    assert.equal(tabs, before);
    assert.equal(source.selected.id, "a");
    source.flushAutoSave = save;
    assert.equal(await groups.apply(copy), true);
    assert.equal(activeTab(tabs).id, "copied");
    assert.equal(groups.tab(peer).id, "b");
    assert.equal(findTab(tabs, "a").tab.location.entityId, "a");
    assert.equal(activeTab(tabs).location.entityId, "a");
    assert.deepEqual(plain(activeTab(tabs).history), history);
    groups.setHistory(source, { back: [], forward: [] });
    assert.deepEqual(plain(findTab(tabs, "a").tab.history), history);

    // A peer can take the inactive source's entry while the current tab saves.
    peer.flushAutoSave = savePeer;
    assert.equal(await groups.apply((state) => openTab(state, home("other"), 101)), true);
    peer.projectHomeOpen = false;
    source.flushAutoSave = async () => {
      await openEntry(fixtures.get("right"));
      return true;
    };
    assert.equal(await groups.apply((state) => duplicateTab(state, "a", "blocked", 102)), false);
    assert.equal(findTab(tabs, "blocked"), null);
    assert.equal(groups.tab(source).id, "other");
    assert.equal(groups.get(tabs.activeGroupId), peer);
    groups.destroy();
    groups.install(initial);
  }

  // Back and Forward only advance when the store confirms the target was restored.
  // An inactive Lore tab can predate a change to another workspace's collection.
  {
    const initial = tabs;
    const [source] = groups.all();
    const main = fixtures.get("main");
    await source.switchSection("lore");
    await openEntry(main, "a");
    await openEntry(main, "b");
    const history = plain(groups.tab(source).history);
    await groups.apply((state) => openTab(focusGroup(state, "main"), home("other"), 101));
    await source.switchSection("writing");
    await source.switchWritingView("reference");
    assert.equal(await groups.apply((state) => duplicateTab(state, "a", "copy", 102)), true);
    assert.equal(source.selected.id, "b");
    for (const [navigate, id] of [
      [shellHistoryBack, "a"],
      [shellHistoryForward, "b"],
    ]) {
      const transition = navigate(groups.tab(source).history, source.currentShellLocation());
      assert.equal(await source.restoreShellLocation(transition.target), true, "accept the restored Lore entry");
      groups.setHistory(source, transition.history);
      assert.equal(source.selected.id, id);
      assert.equal(source.writingView, "reference", "Lore keeps the current Writing preference");
    }
    assert.deepEqual(plain(findTab(tabs, "a").tab.history), history);
    groups.destroy();
    groups.install(initial);
  }

  // The Wiki homepage must survive duplication and a switch back to the original.
  {
    const initial = tabs;
    const [source, peer] = groups.all();
    window.requestAnimationFrame = (callback) => callback();
    await source.switchSection("lore");
    await source.openLoreWiki("a");
    const save = source.flushAutoSave;
    const before = tabs;
    source.flushAutoSave = async () => false;
    assert.equal(await source.showLoreWikiHome(), false);
    assert.equal(tabs, before, "a refused save leaves history alone");
    assert.equal(source.loreWikiEntityId, "a");
    assert.equal(source.selected.id, "a");

    const pending = deferred();
    source.flushAutoSave = () => pending.promise;
    const goingHome = source.showLoreWikiHome();
    source.flushAutoSave = save;
    await groups.apply((state) => duplicateTab(state, "a", "article-copy", 101));
    pending.resolve(true);
    assert.equal(await goingHome, false, "a delayed Home request cannot clear another tab's article");
    assert.equal(source.currentShellLocation().entityId, "a");
    await groups.apply((state) => activateTab(state, "a", 102));

    assert.equal(await source.showLoreWikiHome(), true);
    assert.equal(source.loreWikiEntityId, null);
    assert.equal(source.currentShellLocation().entityId, null);
    const article = groups.tab(source).history.back.at(-1);
    assert.equal(article.view, "wiki");
    assert.equal(article.entityId, "a");
    await peer.switchSection("lore");
    await openEntry(fixtures.get("right"), "a");
    assert.equal(peer.selected.id, "a", "Wiki home releases the article for the other pane");
    assert.equal(await groups.apply((state) => duplicateTab(state, "a", "copy", 103)), true);
    assert.equal(activeTab(tabs).id, "copy");
    assert.equal(await groups.apply((state) => activateTab(state, "a", 104)), true);
    const saved = parseTabsState(serializeTabsState(groups.snapshot()));
    for (const id of ["a", "copy"]) {
      const { location } = findTab(saved, id).tab;
      assert.equal(location.view, "wiki");
      assert.equal(location.entityId, null);
    }
    assert.equal(source.loreWikiOpen, true);
    assert.equal(source.loreWikiEntityId, null);
    assert.equal(source.selected, null);
    delete window.requestAnimationFrame;
    groups.destroy();
    groups.install(initial);
  }

  // Disabling from Extensions must drain the peer after its ordinary save,
  // and keep it frozen until the disable IPC has completed.
  for (const fail of [false, true]) {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "current" };
    let disabled = false;
    main.project.postPluginWebviewMessage = async (_, instance, message) => {
      if (message.type !== "writing.flush") return;
      if (left.webviewFrozen && fail) throw Error("disconnected");
      left.handleWritingStateEvent({
        kind: "flush-reply",
        requestId: message.requestId,
        draft: { ...left.writingLoad, text: left.webviewFrozen ? "aabb" : "aa" },
      });
    };
    assert.equal(await left.flushAutoSave(), true);
    const result = await groups.withConfirmedWebviews([left], "could not disable", async () => {
      await tick();
      assert.equal(left.webviewFrozen, true);
      assert.equal(right.webviewFrozen, false);
      assert.equal(main.state.storedDocuments.a, "aabb");
      disabled = true;
      left.confirmWritingEdits = () => assert.fail("the disabled plugin cannot answer a second flush");
      return groups.apply((state) => pruneTabs(state, (tab) => tab.id !== "a", home("fallback"), 4), [left]);
    });
    assert.equal(result, !fail);
    assert.equal(disabled, !fail);
    assert.equal(groups.all().length, fail ? 2 : 1);
    assert.equal(groups.tab(right).id, "b");
    assert.equal(!!findTab(tabs, "a"), fail);
    assert.equal(tabs.closed.length, 0);
    assert.equal(left.webviewFrozen, false);
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // A shell editor can publish a queued change after the final native
  // confirmation. Save it before the disabled module's tab is removed.
  for (const fail of [false, true]) {
    const initial = tabs;
    const left = groups.get("main");
    const main = fixtures.get("main");
    await openEntry(main);
    if (fail)
      main.project.saveEntry = async () => {
        throw new Error("disk full");
      };
    const result = await groups.withConfirmedWebviews([left], "could not disable", async () => {
      left.updateDocumentBody("last input during disable");
      left.flushAutoSave = async () => assert.fail("must not flush the disabled native editor");
      if (!(await groups.saveFrozenDrafts([left]))) return false;
      return groups.apply((state) => pruneTabs(state, (tab) => tab.id !== "a", home("fallback"), 4), [left]);
    });
    assert.equal(result, !fail);
    assert.equal(!!findTab(tabs, "a"), fail);
    assert.equal(left.webviewFrozen, false);
    if (fail) {
      assert.equal(left.documentBody, "last input during disable");
      assert.equal(left.hasUnsavedChanges, true);
      assert.equal(left.saveError, "disk full");
    } else assert.equal(main.state.storedDocuments.a, "last input during disable");
    groups.destroy();
    groups.install(initial);
  }

  // Moving the right tab to the left replaces both editors. Nothing may be
  // detached until the destination's last draft is on disk.
  for (const fail of [false, true]) {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "loaded" };
    let late = false;
    main.project.postPluginWebviewMessage = async (plugin, instance, message) => {
      if (message.type !== "writing.flush") return;
      assert.equal(instance, "a");
      assert.equal(left.webviewFrozen, late);
      if (late && fail) throw new Error("missing reply");
      left.handleWritingStateEvent({
        kind: "flush-reply",
        requestId: message.requestId,
        draft: late ? { ...left.writingLoad, text: "last edit" } : null,
      });
    };
    right.flushAutoSave = async () => {
      late = true;
      return true;
    };
    const release = left.releasePluginView.bind(left);
    left.releasePluginView = async () => {
      assert.equal(main.state.storedDocuments.a, "last edit");
      detach();
      await release();
    };
    assert.equal(await groups.apply((state) => moveTabToGroup(state, "b", "main", 5)), !fail);
    assert.equal(left.webviewFrozen, false);
    assert.equal(main.state.storedDocuments.a, fail ? "body a" : "last edit");
    assert.equal(tabs.groups.length, fail ? 2 : 1);
    if (fail) assert.equal(left.writingWebview.mounted, true);
    groups.destroy();
    groups.install(initial);
  }

  // A late map command must not inherit approval from a clean map or
  // from the explicit discard of an earlier revision of the same map.
  for (const mode of ["vector", "canvas"]) {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    left.sandboxView = { renderer: "maps" };
    left.mapsEditorMode = mode;
    left.mapsEditorKey = "m";
    left.selected = entity("m", { entity_type: "daena.maps:world-map" });
    let document = null;
    left.vectorSession.registerNativeVectorSession({
      isDirty: () => document !== null,
      closeState: () => [document],
      save: async () => {
        document = null;
      },
      teardown() {},
    });
    const clean = left.captureMapClose();
    right.flushAutoSave = async () => {
      document = {};
      return true;
    };
    assert.equal(await groups.guard(), null);
    assert.equal(await groups.finishNativeEdits(), true);
    assert.equal(groups.draftsClean(), true);
    assert.equal(clean(), false, "other group introduced a map edit after review");
    right.flushAutoSave = async () => true;
    main.ctx.saveDiscardDialog = async () => "discard";
    const discarded = left.captureMapClose();
    assert.equal(await groups.guard(), null);
    assert.equal(discarded(), true, "the reviewed discard is valid while the map stays dirty");
    document = {};
    assert.equal(discarded(), false, "new revision invalidates the discard");
    main.ctx.saveDiscardDialog = async () => "save";
    const saved = left.captureMapClose();
    assert.equal(await groups.guard(), null);
    assert.equal(saved(), true, "saving can replace the document");
    document = {};
    assert.equal(saved(), false, "new edits after save block closing");
    groups.destroy();
    groups.install(initial);
  }

  {
    const initial = tabs;
    const [left] = groups.all();
    left.mapsEditorMode = "physical";
    let preview = "reviewed";
    left.physicalDraft = () => ({ preview, creating: false });
    fixtures.get("main").ctx.confirmDialog = async () => true;
    const discarded = left.captureMapClose();
    assert.equal(await groups.guard(), null);
    assert.equal(discarded(), true);
    preview = "replacement";
    assert.equal(discarded(), false, "a new world preview needs a separate decision");
    groups.destroy();
    groups.install(initial);
  }

  // Language's first approval can predate typing during its neighbour's save.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    left.section = "language";
    const detach = left.trackLanguageMount();
    left.languageWebview.ready = true;
    let changed = false;
    let allow = false;
    const checks = [];
    main.project.postPluginWebviewMessage = async (plugin, instance, message) => {
      checks.push([instance, message.finalCheck]);
      left.handleLanguageStateEvent({ kind: "leave-reply", requestId: message.requestId, allowed: !changed || allow });
    };
    right.flushAutoSave = async () => {
      changed = true;
      return true;
    };
    assert.equal(await groups.guard(), null);
    assert.equal(await groups.finishNativeEdits(), false);
    assert.deepEqual(checks, [
      ["a", false],
      ["a", true],
    ]);
    assert.equal(left.languageWebview.mounted, true);
    allow = true;
    assert.equal(await groups.finishNativeEdits(), true);
    main.project.postPluginWebviewMessage = async () => {
      throw new Error("unreachable");
    };
    assert.equal(await groups.finishNativeEdits(), false);
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // A Writing edit can still be in the child's debounce while the other group saves.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "loaded" };
    let draft = null;
    main.project.postPluginWebviewMessage = async (plugin, instance, message) => {
      assert.equal(instance, "a");
      if (message.type === "writing.flush")
        left.handleWritingStateEvent({ kind: "flush-reply", requestId: message.requestId, draft });
    };
    right.flushAutoSave = async () => {
      draft = { ...left.writingLoad, text: "typed during the other save" };
      return true;
    };
    assert.equal(await groups.guard(), null);
    assert.equal(main.state.storedDocuments.a, "body a");
    assert.equal(await groups.finishNativeEdits(), true);
    assert.equal(main.state.storedDocuments.a, draft.text);
    assert.equal(await groups.finishNativeEdits(), true, "an identical reply is clean");
    assert.equal(main.concurrency.saves.length, 1);
    draft = { ...draft, token: "previous" };
    assert.equal(await groups.finishNativeEdits(), false, "a stale reply cannot approve close");
    const save = main.project.saveEntry;
    draft = { ...left.writingLoad, text: "still editable after cancellation" };
    main.project.saveEntry = async () => {
      throw new Error("offline");
    };
    assert.equal(await groups.finishNativeEdits(), false);
    assert.equal(left.hasUnsavedChanges, true);
    assert.equal(left.documentBody, draft.text);
    main.project.saveEntry = save;
    draft = null;
    assert.equal(await groups.finishNativeEdits(), true, "retry saves the retained draft");
    assert.equal(main.state.storedDocuments.a, left.documentBody);
    main.project.postPluginWebviewMessage = async () => {
      throw new Error("unreachable");
    };
    assert.equal(await groups.finishNativeEdits(), false, "an unreachable child blocks close");
    assert.equal(left.writingWebview.mounted, true);
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // A delivered draft is gone from the child, even if the shell could not
  // apply it while the project was blocked. A transfer can only be claimed once.
  for (const chunked of [false, true]) {
    const initial = tabs;
    const [left] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "current" };
    main.state.projectDiagnostics = ["external edit"];
    let claims = 0;
    main.project.takePluginTextTransfer = async () => {
      claims++;
      return "held";
    };
    main.project.postPluginWebviewMessage = async (plugin, instance, msg) => {
      if (msg.type === "writing.flush")
        left.handleWritingStateEvent({ kind: "flush-reply", requestId: msg.requestId, draft: null });
    };
    left.handleWritingStateEvent({
      kind: "draft",
      draft: { ...left.writingLoad, ...(chunked ? { transfer: "t" } : { text: "held" }) },
    });
    await left.writingDraftQueue;
    assert.equal(groups.hasPendingChanges(), true);
    assert.equal(await groups.guard(), "save");
    assert.equal(await groups.finishNativeEdits(), false);
    assert.equal(main.state.storedDocuments.a, "body a");
    main.state.projectDiagnostics = [];
    assert.equal(await groups.finishNativeEdits(), true);
    assert.equal(main.state.storedDocuments.a, "held");
    assert.equal(claims, chunked ? 1 : 0);
    assert.equal(groups.hasPendingChanges(), false);
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // A recovery copy is an explicit escape from the blocked import path.
  // Only the version actually written may be released.
  {
    const initial = tabs;
    const [left] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "current" };
    main.state.projectDiagnostics = ["external edit"];
    main.project.postPluginWebviewMessage = async (plugin, instance, msg) => {
      if (msg.type === "writing.flush")
        left.handleWritingStateEvent({ kind: "flush-reply", requestId: msg.requestId, draft: null });
    };
    const type = (text) => left.enqueueWritingDraft({ ...left.writingLoad, text });
    await type(main.state.storedDocuments.a);
    assert.equal(left.hasPendingWritingDraft, false, "entering read-only mode can republish unchanged text");
    assert.equal(await groups.guard(), null);
    await type("first");
    main.project.saveRecoveryCopy = async () => {
      throw new Error("offline");
    };
    await left.savePendingWritingCopy();
    assert.equal(left.canRecoverWritingDraft, true);
    const copy = deferred();
    main.project.saveRecoveryCopy = () => copy.promise;
    const writing = left.savePendingWritingCopy();
    await type("second");
    copy.resolve("first.md");
    await writing;
    assert.equal(await groups.guard(), "save", "the newer draft is still blocked");
    main.project.saveRecoveryCopy = async (id, text) => {
      assert.equal(id, "a");
      assert.equal(text, "second");
      return "second.md";
    };
    await left.savePendingWritingCopy();
    await type("second");
    assert.equal(await groups.guard(), null, "duplicate delivery of recovered text is safe");
    assert.equal(await groups.finishNativeEdits(), true);
    assert.equal(main.state.storedDocuments.a, "body a", "the checkpoint was never overwritten");
    await type("third");
    assert.equal(await groups.guard(), "save");
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // Diagnostics can arrive between the shell's autosave and the next
  // native publication. Recover the newest text without accepting unrelated fields.
  for (const scenario of ["shell", "both", "field", "newer"]) {
    const initial = tabs;
    const [left] = groups.all();
    const main = fixtures.get("main");
    await openEntry(main);
    const detach = left.trackWritingMount();
    left.writingWebview.ready = true;
    left.writingLoad = { entityId: "a", token: "current" };
    main.project.postPluginWebviewMessage = async (_, instance, msg) => {
      if (msg.type === "writing.flush")
        left.handleWritingStateEvent({ kind: "flush-reply", requestId: msg.requestId, draft: null });
    };
    await left.enqueueWritingDraft({ ...left.writingLoad, text: "aa" });
    if (scenario === "field") left.markEntryDirty({ fieldKey: "title" });
    main.state.projectDiagnostics = ["external edit"];
    const text = scenario === "shell" ? "aa" : "aabb";
    await left.enqueueWritingDraft({ ...left.writingLoad, text });
    assert.equal(await groups.guard(), "save");
    assert.equal(left.canRecoverWritingDraft, true);
    const copy = deferred();
    main.project.saveRecoveryCopy = async (id, body) => {
      assert.equal(id, "a");
      assert.equal(body, text);
      return copy.promise;
    };
    const copying = left.savePendingWritingCopy();
    if (scenario === "newer") await left.enqueueWritingDraft({ ...left.writingLoad, text: "aabbcc" });
    copy.resolve("saved.md");
    await copying;
    const blocked = scenario === "field" || scenario === "newer";
    assert.equal(left.canRecoverWritingDraft, scenario === "newer");
    assert.equal(left.hasUnsavedChanges, blocked);
    assert.equal(left.dirtyFieldKeys.has("title"), scenario === "field");
    assert.equal(await groups.guard(), blocked ? "save" : null);
    assert.equal(await groups.finishNativeEdits(), !blocked);
    assert.equal(main.state.storedDocuments.a, "body a");
    detach();
    groups.destroy();
    groups.install(initial);
  }

  // A hidden Language check cannot ask a question the user cannot see.
  {
    const { checkWithoutPrompt, confirm, confirmState, resolveConfirm } =
      await import("../packages/modules/language/src/confirm.svelte.ts");
    assert.equal(await checkWithoutPrompt(() => confirm("Unsaved", "Discard?")), false);
    assert.equal(confirmState.open, false);
    await assert.rejects(
      checkWithoutPrompt(async () => {
        throw new Error("guard error");
      }),
      /guard error/,
    );
    const visible = confirm("Unsaved", "Discard?");
    const queued = confirm("Later", "Another decision?");
    resolveConfirm(false);
    assert.equal(confirmState.title, "Later");
    resolveConfirm(true);
    assert.equal(await queued, true);
    assert.equal(confirmState.open, false);
    const retry = confirm("Unsaved", "Discard?");
    assert.equal(confirmState.open, true);
    resolveConfirm(false);
    assert.equal(await visible, false);
    assert.equal(await retry, false);
  }

  // Home can cover the old selection while the other group creates its first document.
  for (const returnVia of ["move", "sidebar"]) {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    const peer = fixtures.get("right");
    let document = null;
    main.project.listDocuments = peer.project.listDocuments = async () => (document ? [document] : []);
    peer.project.saveEntry = async (payload) => {
      document = { ...payload.document, revision: "r2" };
      return { document_revision: document.revision, field_revisions: [] };
    };
    await left.switchSection("lore");
    await openEntry(main);
    assert.equal(left.loadedDocumentRevision, "");
    await left.openProjectHome();
    await right.switchSection("lore");
    await openEntry(peer);
    right.updateDocumentBody("saved on the right");
    if (returnVia === "move") {
      // Restoring the moved tab must supersede any unfinished refresh behind Home.
      const refresh = deferred();
      main.project.listDocuments = () => {
        main.project.listDocuments = peer.project.listDocuments;
        return refresh.promise;
      };
      assert.equal(await groups.apply((state) => moveTabToGroup(state, "b", "main", 4)), true);
      assert.equal(left.selectedLoading, false);
      refresh.resolve([]);
      await Promise.resolve();
    } else {
      assert.equal(await groups.apply((state) => closeTab(state, "b", 4, home("fresh"))), true);
      assert.equal(left.projectHomeOpen, true);
      await left.switchSection("lore");
    }
    assert.equal(left.documentBody, "saved on the right");
    assert.equal(left.loadedDocumentRevision, "r2");
    let expectedRevision;
    main.project.saveEntry = async (payload, options) => {
      expectedRevision = options.expectedRevision;
      document = { ...payload.document, revision: "r3" };
      return { document_revision: document.revision, field_revisions: [] };
    };
    left.updateDocumentBody(left.documentBody + " and extended");
    assert.equal(await left.flushAutoSave(), true);
    assert.equal(expectedRevision, "r2");
    assert.equal(document.body, "saved on the right and extended");
    groups.destroy();
    groups.install(initial);
  }

  // A graph gesture opens the Library in its own group and leaves the saved graph and history intact.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const source = fixtures.get("right");
    await right.switchSection("lore");
    await openEntry(source, "b");
    right.sandboxView = { plugin: { id: "daena.lore" }, view: { id: "graph" }, renderer: "webview" };
    const ref = { pluginId: "daena.lore", instanceId: "b" };
    assert.equal(groups.forWebview([ref], ref.pluginId, ref), right);
    const before = plain(groups.tab(right).history);
    const target = source.state.entities.find((entry) => entry.id === "a");
    const origin = await groups.openNewTab(
      right,
      "from-graph",
      { entityId: target.id, destination: "search" },
      async () => {
        await right.selectSearchResult(target);
      },
    );
    assert.equal(origin.location.view, "graph");
    assert.deepEqual(plain(findTab(tabs, "b").tab.history), before);
    assert.equal(groups.tab(right).id, "from-graph");
    assert.equal(right.currentWorkspaceLocationView(), "library");
    assert.equal(right.selected.id, target.id);
    assert.equal(groups.tab(left).id, "a");
    assert.equal(groups.forWebview([ref], ref.pluginId, ref), undefined, "the old graph can no longer navigate");
    groups.destroy();
    groups.install(initial);
  }

  // The sole source editor can still receive input while the destination graph unmounts.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    await left.switchSection("lore");
    await openEntry(main);
    await right.switchSection("lore");
    right.sandboxView = { plugin: { id: "daena.lore" }, view: { id: "graph" }, renderer: "webview" };
    const started = deferred();
    const resume = deferred();
    fixtures.get("right").ctx.closePluginWebview = async () => {
      started.resolve();
      await resume.promise;
    };
    const before = tabs;
    const move = (state) => moveTabToGroup(state, "a", "right", 4);
    const moving = groups.apply(move);
    await started.promise;
    left.updateDocumentBody("late edit");
    resume.resolve();
    assert.equal(await moving, false);
    assert.equal(tabs, before);
    assert.deepEqual(groups.all(), [left, right]);
    assert.equal(left.documentBody, "late edit");
    assert.equal(left.hasUnsavedChanges, true);
    assert.equal(right.projectionSandboxOpen("lore"), true);
    assert.equal(await groups.apply(move), true, "the move can be retried");
    assert.equal(main.state.storedDocuments.a, "late edit");
    groups.destroy();
    groups.install(initial);
  }

  // Quick Open must show the chosen house even if a retained tree belongs to the peer.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const type = "daena.houses:house";
    fixtures.get("main").state.manifests.houses = { schemas: [{ entityTypes: [{ id: type }] }] };
    await left.switchSection("houses");
    await left.switchHousesView("tree");
    left.treeRootId = "a";
    await left.switchSection("lore");
    await right.switchSection("houses");
    await right.selectEntity(entity("a", { entity_type: type }));
    tabs = focusGroup(tabs, "main");
    await left.selectSearchResult(entity("b", { entity_type: type }));
    assert.equal(left.currentShellLocation().view, "houses");
    assert.equal(left.currentShellLocation().entityId, "b");
    assert.equal(right.currentShellLocation().entityId, "a");
    assert.equal(tabs.activeGroupId, "main");
    await left.switchHousesView("tree");
    assert.equal(left.housesView, "houses");
    assert.equal(tabs.activeGroupId, "right", "the retained tree still checks ownership");
    groups.destroy();
    groups.install(initial);
  }

  // Restoring a tree onto another tree is different from clicking the active Tree button.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    for (const [store, id] of [
      [left, "a"],
      [right, "b"],
    ]) {
      await store.switchSection("houses");
      await store.switchHousesView("tree");
      store.treeRootId = id;
      store.treeSession = { houseId: id, expansions: [id], selectedPersonId: null, selectedRelationshipId: null };
    }
    const session = plain(left.treeSession);
    window.requestAnimationFrame = (callback) => callback();
    assert.equal(await groups.apply((state) => moveTabToGroup(state, "a", "right", 4)), true);
    delete window.requestAnimationFrame;
    assert.equal(right.treeRootId, "a");
    assert.deepEqual(plain(right.treeSession), session);
    assert.deepEqual(plain(activeTab(tabs).location.moduleState), session);
    await right.switchHousesView("tree");
    assert.equal(right.treeRootId, null);
    assert.equal(right.treeSession, null);
    groups.destroy();
    groups.install(initial);
  }

  // Project/window close must drain input again after the native close sweep.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    await left.switchSection("lore");
    await openEntry(fixtures.get("main"));
    await right.switchSection("lore");
    right.sandboxView = { plugin: { id: "daena.lore" }, view: { id: "graph" }, renderer: "webview" };
    assert.equal(await groups.guard(), null);
    left.editorRef = {
      flushPendingChanges() {
        left.editorRef = null;
        left.updateDocumentBody("typed during close");
      },
    };
    assert.equal(groups.draftsClean(), false);
    assert.equal(left.hasUnsavedChanges, true);
    assert.equal(await groups.guard(), null, "retry saves the delayed edit");
    assert.equal(fixtures.get("main").state.storedDocuments.a, "typed during close");
    assert.equal(groups.draftsClean(), true);
    groups.destroy();
    groups.install(initial);
  }

  // A full strip must not prompt, save or leave its editor to reject New.
  // Opening in a new group must still work without temporarily exceeding the cap.
  {
    const initial = tabs;
    let full = createTabsState(home("first"), "main", 1);
    for (let i = 1; i < TAB_GROUP_LIMIT; i++) full = openTab(full, home(String(i)), i);
    groups.install(full);
    const left = groups.get("main");
    left.projectHomeOpen = true;
    left.flushAutoSave = async () => assert.fail("the full strip must not leave");
    assert.equal(await groups.openNewTab(left, "extra", {}, async () => assert.fail("no slot")), null);
    assert.equal(tabs, full);
    assert.equal(await groups.openToSide(left, "split", undefined, async () => {}), true);
    assert.equal(activeTab(tabs).id, "split");
    assert.equal(tabs.groups[0].tabs.length, TAB_GROUP_LIMIT);
    assert.deepEqual(parseTabsState(serializeTabsState(tabs)), tabs);
    groups.destroy();
    groups.install(initial);
  }

  // Full groups may reuse an exact destination without inserting a
  // temporary tab. The current entry itself still requests a real copy.
  {
    const initial = tabs;
    groups.install(createTabsState(home("first"), "main", 1));
    const main = fixtures.get("main");
    const left = main.store;
    await left.switchSection("lore");
    await openEntry(main, "a");
    let full = groups.snapshot();
    const article = activeTab(full);
    full = openTab(full, { ...article, id: "wiki", location: { ...article.location, view: "wiki" } }, 2);
    for (let i = 2; i < TAB_GROUP_LIMIT; i++) full = openTab(full, home(String(i)), i);
    groups.install(full);
    await openEntry(main, "b");
    full = tabs;
    const navigate = () => assert.fail("a full strip never runs the new-tab callback");
    const save = left.flushAutoSave;
    left.flushAutoSave = async () => false;
    await groups.openNewTab(left, "extra", { entityId: "a" }, navigate);
    assert.equal(tabs, full, "a refused save must keep the source active");
    left.flushAutoSave = save;
    await groups.openNewTab(left, "extra", { entityId: "a", dedupe: false }, navigate);
    assert.equal(tabs, full);
    await groups.openNewTab(left, "extra", { entityId: "a" }, navigate);
    assert.equal(activeTab(tabs).id, "first");
    assert.equal(left.selected.id, "a");
    assert.equal(tabs.groups[0].tabs.length, TAB_GROUP_LIMIT);
    window.requestAnimationFrame = (callback) => callback();
    await groups.openNewTab(left, "extra", { entityId: "a", destination: "wiki" }, navigate);
    delete window.requestAnimationFrame;
    assert.equal(activeTab(tabs).id, "wiki");
    await groups.openNewTab(left, "extra", { entityId: "a", destination: "search" }, navigate);
    assert.equal(activeTab(tabs).id, "first");
    groups.install({ ...tabs, closed: [{ ...article, id: "closed" }] });
    const group = tabs.groups[0];
    await openEntry(main, "b");
    assert.equal(groups.canReopen(group), false, "the saved active location still points to a");
    groups.install(groups.snapshot());
    await openEntry(main, "a");
    assert.equal(groups.canReopen(tabs.groups[0]), true, "a live match enables Reopen before persistence");
    assert.equal(await groups.apply((state) => reopenClosedTab(state, 101)), true);
    assert.equal(tabs.closed.length, 0);
    assert.equal(tabs.groups[0].tabs.length, TAB_GROUP_LIMIT);
    groups.destroy();
    groups.install(initial);
  }

  // Freeze before the save, hold through deletion, and always thaw after
  // cancellation or failure. Only the initiating pane is blocked.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    await left.switchSection("lore");
    await openEntry(main);
    const save = left.flushAutoSave;
    left.flushAutoSave = async () => {
      assert.equal(left.archivingEntityId, "a");
      return false;
    };
    assert.equal(await groups.withArchiveGuard(left, "a", () => assert.fail("save was refused")), false);
    assert.equal(left.archivingEntityId, null);
    left.flushAutoSave = save;
    left.updateDocumentBody("final edit");
    const started = deferred();
    const commit = deferred();
    const pending = groups.withArchiveGuard(left, "a", async () => {
      started.resolve();
      return commit.promise;
    });
    await started.promise;
    assert.equal(main.state.storedDocuments.a, "final edit");
    assert.equal(left.archivingEntityId, "a");
    assert.equal(right.archivingEntityId, null);
    assert.equal(groups.redirectEntry(right, "a"), true);
    assert.equal(groups.redirectEntry(right, "b"), false);
    commit.reject(new Error("archive failed"));
    await assert.rejects(pending, /archive failed/);
    assert.equal(left.archivingEntityId, null);
    assert.equal(left.selected.id, "a");
    assert.equal(
      await groups.withArchiveGuard(left, "a", async () => {
        await groups.entryRemoved("a", home("new"));
        return true;
      }),
      true,
    );
    assert.equal(left.archivingEntityId, null);
    assert.deepEqual(groups.all(), [right]);
    groups.destroy();
    groups.install(initial);
  }

  // Archive before the live editor has been snapshotted. Restore the
  // neighbour once, and fall back to the workspace when reopening the entry.
  {
    const initial = tabs;
    groups.install(createTabsState(home("first"), "main", 1));
    const main = fixtures.get("main");
    const left = main.store;
    await left.switchSection("lore");
    await openEntry(main, "b");
    assert.equal(await groups.apply((state) => openTab(state, home("current"), 2)), true);
    await left.switchSection("lore");
    await openEntry(main, "a");
    assert.equal(await groups.apply((state) => duplicateTab(state, "current", "copy", 3)), true);
    main.state.entities = main.state.entities.filter((entity) => entity.id !== "a");
    await groups.entryRemoved("a", home("replacement"));
    assert.equal(left.selected.id, "b");
    assert.equal(activeTab(tabs).id, "first");
    assert.deepEqual(
      tabs.closed.map((tab) => tab.id),
      ["current", "copy"],
    );
    assert.equal(await groups.apply((state) => reopenClosedTab(state, 4)), true);
    assert.equal(activeTab(tabs).id, "copy");
    assert.equal(left.selected, null);
    assert.equal(activeTab(tabs).location.section, "lore");
    assert.equal(activeTab(tabs).location.entityId, null);
    // A plugin's committed deletion must reach the coordinator before it
    // clears the live selection, even if the tab's last snapshot is empty.
    await openEntry(main, "b");
    let removal;
    main.ctx.refreshAfterEntityMutation = ({ entityId, removed }) => {
      assert.equal(removed, true);
      assert.equal(left.selected.id, entityId);
      return (removal = groups.entryRemoved(entityId, home("replacement")));
    };
    left.handleLanguageStateEvent({ kind: "entity-changed", entityId: "b", deleted: true });
    assert.ok(removal);
    await removal;
    assert.equal(activeTab(tabs).id, "replacement");
    assert.equal(left.projectHomeOpen, true);
    assert.deepEqual(
      tabs.closed.map((tab) => tab.id),
      ["current", "first", "copy"],
    );
    groups.destroy();
    groups.install(initial);
  }

  // Archiving on the right also invalidates selections covered by Home on the left.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    await left.switchSection("lore");
    await openEntry(fixtures.get("main"));
    await left.openLoreWiki("a");
    await left.openProjectHome();
    await right.switchSection("lore");
    await openEntry(fixtures.get("right"));
    await groups.entryRemoved("a", home("fresh"));
    assert.equal(right.selected, null);
    assert.equal(left.projectHomeOpen, true);
    assert.equal(left.loreWikiEntityId, null);
    assert.deepEqual(groups.all(), [left]);
    assert.equal(tabs.closed.at(-1).id, "b");
    assert.equal(tabs.closed.at(-1).location.entityId, "a");
    await left.switchSection("lore");
    assert.equal(left.currentShellLocation().entityId, null);
    assert.equal(left.selected, null);
    assert.equal(left.documentBody, "");
    await openEntry(fixtures.get("main"), "b");
    left.treeRootId = "a";
    left.treeSession = { houseId: "a", expansions: [] };
    await groups.entryRemoved("a", home("fresh"));
    assert.equal(left.treeRootId, null);
    assert.equal(left.treeSession, null);
    assert.equal(left.selected.id, "b", "unrelated selections survive");
    groups.destroy();
    groups.install(initial);
  }

  // Quick Open must leave the old article and honor a refused Settings leave.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const main = fixtures.get("main");
    const [a, b] = main.state.entities;
    await left.switchSection("lore");
    await left.openLoreWiki(a.id);
    await left.selectSearchResult(b);
    assert.equal(left.loreWikiOpen, false);
    assert.equal(left.loreWikiEntityId, null);
    assert.equal(left.currentShellLocation().view, "library");
    assert.equal(left.currentShellLocation().entityId, b.id);
    await right.switchSection("lore");
    await right.selectEntity(a);
    assert.equal(right.currentShellLocation().entityId, a.id);
    right.clearSelection();
    left.showSettings = true;
    left.settingsSurface = "project";
    left.projectSection = "fields";
    const history = plain(groups.tab(left).history);
    const dismiss = main.ctx.dismissSettings;
    main.ctx.dismissSettings = async () => false;
    await left.selectSearchResult(a);
    assert.equal(left.showSettings, true);
    assert.equal(left.selected.id, b.id);
    assert.deepEqual(plain(groups.tab(left).history), history);
    main.ctx.dismissSettings = dismiss;
    await left.selectSearchResult(a);
    assert.equal(left.showSettings, false);
    assert.equal(left.currentShellLocation().entityId, a.id);
    assert.equal(groups.tab(left).history.back.at(-1).kind, "project");
    groups.destroy();
    groups.install(initial);
  }

  // A newly created house uses the entry view even when the peer owns the old tree.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const type = "daena.houses:house";
    await left.switchSection("houses");
    await left.switchHousesView("tree");
    left.treeRootId = "a";
    await left.switchSection("lore");
    await right.switchSection("houses");
    await right.selectEntity(entity("a", { entity_type: type }));
    left.showEntryWorkspace("houses");
    await left.selectEntity(entity("b", { entity_type: type }), false);
    assert.equal(left.currentShellLocation().view, "houses");
    assert.equal(left.currentShellLocation().entityId, "b");
    assert.equal(right.currentShellLocation().entityId, "a");
    assert.equal(left.treeRootId, "a", "manual return to Tree retains its previous root");
    groups.destroy();
    groups.install(initial);
  }

  // A save can finish successfully while newer input is still pending in the destination.
  {
    const initial = tabs;
    const [destination, source] = groups.all();
    const fixture = fixtures.get("main");
    destination.projectHomeOpen = false;
    await openEntry(fixture);
    const save = fixture.project.saveEntry;
    const started = deferred();
    const resume = deferred();
    fixture.project.saveEntry = async (data) => {
      started.resolve();
      await resume.promise;
      return await save(data);
    };
    destination.updateDocumentBody("first edit");
    const refuse = () => assert.fail("navigation must keep the newer draft in the original tab");
    const opening = groups.openToSide(source, "side", undefined, refuse);
    await started.promise;
    destination.updateDocumentBody("last edit");
    resume.resolve();
    assert.equal(await opening, false);
    assert.equal(fixture.state.storedDocuments.a, "first edit");
    assert.equal(destination.documentBody, "last edit");
    assert.equal(destination.hasUnsavedChanges, true);
    assert.equal(groups.tab(destination).id, "a");
    fixture.project.saveEntry = save;

    // Even an editor debounce that fires during native release must be observed before clearSelection.
    const release = destination.releasePluginView.bind(destination);
    destination.releasePluginView = async () => {
      await release();
      destination.editorRef = { flushPendingChanges: () => destination.updateDocumentBody("debounced input") };
    };
    assert.equal(await groups.openToSide(source, "side", undefined, refuse), false);
    assert.equal(destination.documentBody, "debounced input");
    assert.equal(groups.tab(destination).id, "a");
    destination.editorRef = null;

    // Backups and Markdown exports flush both sides, including a folded editor, without leave prompts.
    source.projectHomeOpen = false;
    await openEntry(fixtures.get("right"), "b");
    source.updateDocumentBody("right draft");
    destination.setPanelWidth(0);
    source.canLeaveLanguageSection = async () => assert.fail("export must not navigate");
    assert.equal(await groups.flushDrafts(), true);
    assert.equal(fixture.state.storedDocuments.a, "debounced input");
    assert.equal(fixtures.get("right").state.storedDocuments.b, "right draft");
    destination.updateDocumentBody("conflicted");
    destination.documentConflict = { paths: [], diagnostics: [] };
    assert.equal(await groups.flushDrafts(), false, "an unsavable folded draft blocks export");
    groups.destroy();
    groups.install(initial);
  }

  // Returning from Tree must not revive a House now being edited by the peer, or vice versa.
  {
    const initial = tabs;
    const [left, right] = groups.all();
    const house = entity("a", { entity_type: "daena.houses:house" });
    await left.switchSection("houses");
    await left.selectEntity(house);
    await left.switchHousesView("tree");
    await right.switchSection("houses");
    await right.selectEntity(house);
    tabs = focusGroup(tabs, "main");
    const history = plain(groups.tab(left).history);
    await left.switchHousesView("houses");
    assert.equal(left.housesView, "tree");
    assert.equal(left.currentShellLocation().entityId, null);
    assert.deepEqual(plain(groups.tab(left).history), history);
    assert.equal(groups.get(tabs.activeGroupId), right);
    right.clearSelection();
    await left.switchHousesView("houses");
    left.treeRootId = "b";
    await right.selectEntity(entity("b"));
    tabs = focusGroup(tabs, "main");
    await left.switchHousesView("tree");
    assert.equal(left.housesView, "houses");
    assert.equal(groups.get(tabs.activeGroupId), right);
    groups.destroy();
    groups.install(initial);
  }

  // A different editor can open the destination during a save. A losing
  // selection or tab switch must not consume history or detach the old view.
  {
    const initial = tabs;
    const [source, peer] = groups.all();
    await groups.apply((state) => focusGroup(state, "main", 4));
    source.projectHomeOpen = peer.projectHomeOpen = false;
    const [target, original] = fixtures.get("main").state.entities;
    await source.selectEntity(original);
    const save = source.flushAutoSave;
    const delayed = deferred();
    source.flushAutoSave = () => delayed.promise;
    const history = plain(groups.tab(source).history);
    const selecting = source.selectEntity(target);
    await peer.selectEntity(target);
    delayed.resolve(true);
    await selecting;
    assert.equal(source.selected?.id, original.id, "the peer acquired the entry during the save");
    assert.equal(peer.selected?.id, target.id);
    assert.deepEqual(plain(groups.tab(source).history), history);
    assert.equal(groups.get(tabs.activeGroupId), peer);
    source.flushAutoSave = save;
    peer.clearSelection();
    await groups.apply((state) => focusGroup(state, "main", 4));
    await source.selectEntity(target);
    await groups.apply((state) => openTab(state, home("other"), 5));
    const release = source.releasePluginView.bind(source);
    const pending = deferred();
    source.flushAutoSave = () => pending.promise;
    source.releasePluginView = async () => assert.fail("a conflicted switch must not release its editor");
    const switching = groups.apply((state) => activateTab(state, "a", 6));
    await peer.selectEntity(target);
    pending.resolve(true);
    assert.equal(await switching, false);
    assert.equal(groups.tab(source).id, "other");
    assert.equal(groups.get(tabs.activeGroupId), peer);
    assert.equal(source.currentShellLocation().kind, "home");
    assert.equal(peer.selected?.id, target.id);

    // Once all guards have passed the destination belongs to the switching group,
    // including the interval between native teardown and the end of restoration.
    peer.clearSelection();
    source.flushAutoSave = save;
    const releasing = deferred();
    const resume = deferred();
    source.releasePluginView = async () => {
      releasing.resolve();
      await resume.promise;
      await release();
    };
    const accepted = groups.apply((state) => activateTab(state, "a", 7));
    await releasing.promise;
    await peer.selectEntity(target);
    assert.equal(peer.selected, null, "pending tab restoration owns its destination");
    resume.resolve();
    assert.equal(await accepted, true);
    assert.equal(source.selected?.id, target.id);
    source.clearSelection();
    await peer.selectEntity(target);
    assert.equal(peer.selected?.id, target.id, "ownership is released after the switch");

    // A row action must keep its target during the asynchronous entity lookup
    // and release it even if that lookup fails.
    peer.clearSelection();
    source.releasePluginView = release;
    await groups.apply((state) => focusGroup(state, "main", 8));
    const lookup = deferred();
    const lookupStarted = deferred();
    const row = groups.openNewTab(source, "row", { entityId: target.id }, async () => {
      lookupStarted.resolve();
      await lookup.promise;
      throw new Error("lookup failed");
    });
    await lookupStarted.promise;
    await peer.selectEntity(target);
    assert.equal(peer.selected, null, "a row link holds the target while it loads");
    lookup.resolve();
    await assert.rejects(row, /lookup failed/);
    await peer.selectEntity(target);
    assert.equal(peer.selected?.id, target.id, "a failed lookup releases the entry");

    groups.destroy();
    groups.install(initial);
  }

  const [left, right] = groups.all();
  const leftFixture = fixtures.get("main");
  const rightFixture = fixtures.get("right");
  for (const [fixture, id] of [
    [leftFixture, "a"],
    [rightFixture, "b"],
  ]) {
    fixture.store.projectHomeOpen = false;
    await openEntry(fixture, id);
    fixture.store.updateDocumentBody("draft " + id);
    fixture.store.cancelAutoSave();
    groups.record(fixture.store, { kind: "settings", section: "general" });
  }
  const histories = () => groups.all().map((store) => plain(groups.tab(store).history));
  const before = histories();
  const snapshot = parseTabsState(serializeTabsState(groups.snapshot()));
  assert.deepEqual(
    snapshot.groups.map((g) => g.tabs[0].location.entityId),
    ["a", "b"],
  );
  assert.equal(leftFixture.concurrency.saves.length, 0);
  assert.equal(rightFixture.concurrency.saves.length, 0);
  assert.equal(groups.hasPendingChanges(), true);
  await groups.apply((state) => focusGroup(state, "main", 4));
  assert.deepEqual(groups.all(), [left, right]);
  assert.equal(left.hasUnsavedChanges, true);
  assert.equal(right.hasUnsavedChanges, true);
  await left.selectEntity(leftFixture.state.entities[1]);
  assert.equal(activeTab(tabs).id, "b", "an active entry redirects before flushing the initiating store");
  assert.equal(left.hasUnsavedChanges, true);
  assert.deepEqual(histories(), before);
  assert.equal(left.ctx.shownWebviewInstance, "a");
  assert.equal(right.ctx.shownWebviewInstance, "b");

  assert.equal(groups.forInstance("a"), left);
  assert.equal(groups.forInstance("b"), right);
  const pluginId = "daena.writing";
  const shown = ["a", "b"].map((instanceId) => ({ instanceId, pluginId }));
  assert.equal(groups.forWebview(shown, pluginId, { instanceId: "a" }), left);
  assert.equal(groups.forWebview(shown, pluginId, { instanceId: "b" }), right);
  assert.equal(groups.forWebview(shown, pluginId, { instanceId: null }), right, "external windows route to focus");
  for (const [plugin, handler] of [
    ["daena.writing", "handleWritingStateEvent"],
    ["daena.language", "handleLanguageStateEvent"],
  ]) {
    const external = groups.forWebview([], plugin, { instanceId: null });
    assert.equal(external, right);
    external[handler]({ kind: "open-entity", entityId: "external", newTab: true }, null);
    assert.deepEqual(rightFixture.calls.at(-1), ["openEntityFromWebview", "external", true, null]);
    left[handler]({ kind: "open-entity", entityId: "embedded" }, "a");
    assert.deepEqual(leftFixture.calls.at(-1), ["openEntityFromWebview", "embedded", false, "a"]);
  }
  assert.equal(groups.forWebview(shown, pluginId, { instanceId: "hidden" }), undefined);
  assert.equal(groups.forWebview(shown, pluginId, { instanceId: 12 }), undefined);
  assert.equal(
    groups.forWebview(shown, "daena.language", { instanceId: "a" }),
    undefined,
    "a prior plugin on the active tab is stale",
  );
  assert.equal(
    groups.forWebview([shown[1]], pluginId, { instanceId: "a" }),
    undefined,
    "a shell surface cannot receive a hidden editor's event",
  );
  // Both locations can change before the debounce fires. Neither should
  // redirect focus based on the previous occupant of the other pane.
  const original = [left.selected, right.selected];
  [left.selected, right.selected] = [right.selected, left.selected];
  const swapped = groups.snapshot();
  assert.equal(swapped.activeGroupId, tabs.activeGroupId);
  assert.deepEqual(
    swapped.groups.map((group) => group.tabs[0].location.entityId),
    ["b", "a"],
  );
  [left.selected, right.selected] = original;

  const calls = [];
  const move = (state) => moveTabToGroup(state, "a", "right", 5);
  const save = [left.flushAutoSave, right.flushAutoSave];
  const language = [left.canLeaveLanguageSection, right.canLeaveLanguageSection];
  const release = [left.releasePluginView.bind(left), right.releasePluginView.bind(right)];
  for (const [i, store] of [left, right].entries()) {
    store.flushAutoSave = async () => {
      calls.push("save" + i);
      return true;
    };
    store.releasePluginView = async () => {
      calls.push("release" + i);
      await release[i]();
    };
  }
  for (const refused of [0, 1]) {
    for (const [i, store] of [left, right].entries()) {
      store.canLeaveLanguageSection = async () => {
        calls.push("ask" + i);
        return refused !== i;
      };
    }
    const unchanged = tabs;
    calls.length = 0;
    assert.equal(await groups.apply(move), false);
    assert.equal(tabs, unchanged);
    assert.deepEqual(calls, refused === 0 ? ["save0", "ask0"] : ["save0", "ask0", "save1", "ask1"]);
    assert.deepEqual(histories(), before);
    assert.deepEqual(
      groups.all().map((store) => store.documentBody),
      ["draft a", "draft b"],
    );
    assert.deepEqual(groups.all(), [left, right]);
    calls.length = 0;
    assert.equal(await groups.guard(), "language", "project close guards every store serially");
    assert.deepEqual(calls, refused === 0 ? ["save0", "ask0"] : ["save0", "ask0", "save1", "ask1"]);
  }
  for (const key of ["homeEditor", "calendarEditor"]) {
    right[key] = { requestClose: async () => false };
    left.canLeaveLanguageSection = async () => true;
    assert.equal(await groups.guard(), "draft");
    assert.equal(await groups.apply(move), false);
    assert.deepEqual(groups.all(), [left, right]);
    assert.deepEqual(histories(), before);
    right[key] = undefined;
  }
  // Removing the unfocused left group leaves the focused tab id unchanged.
  calls.length = 0;
  left.flushAutoSave = async () => {
    calls.push("save0");
    return false;
  };
  assert.equal(await groups.apply((state) => closeTab(state, "a", 6, home("fresh"))), false);
  assert.deepEqual(calls, ["save0"]);
  assert.equal(groups.get("main"), left);
  for (const [i, store] of [left, right].entries()) {
    store.flushAutoSave = save[i];
    store.canLeaveLanguageSection = language[i];
  }
  // Focus changes while a save and history callback are outstanding cannot retarget either.
  const saving = deferred();
  const started = deferred();
  leftFixture.project.saveEntry = async (payload) => {
    started.resolve(payload.document.entity_id);
    await saving.promise;
    return { document_revision: "r2", field_revisions: [] };
  };
  const pending = left.flushAutoSave();
  assert.equal(await started.promise, "a");
  await groups.apply((state) => focusGroup(state, "main", 7));
  await groups.apply((state) => focusGroup(state, "right", 8));
  left.ctx.recordShellDeparture({ kind: "home" });
  saving.resolve();
  assert.equal(await pending, true);
  assert.equal(findTab(tabs, "a").tab.history.back.at(-1).kind, "home");
  assert.deepEqual(plain(findTab(tabs, "b").tab.history), before[1]);
  assert.equal(right.documentBody, "draft b");
  assert.equal(groups.hasPendingChanges(), true, "the second store still blocks unload");

  // A late history write must survive both the save and the native release.
  const closingSave = deferred();
  const releasing = deferred();
  const released = deferred();
  left.flushAutoSave = () => closingSave.promise;
  left.releasePluginView = async () => {
    releasing.resolve();
    await released.promise;
  };
  const closing = groups.apply((state) => closeTab(state, "a", 9, home("fresh")));
  right.ctx.recordShellDeparture({ kind: "home" });
  left.ctx.recordShellDeparture({ kind: "project", section: "overview" });
  closingSave.resolve(true);
  await releasing.promise;
  right.ctx.recordShellDeparture({ kind: "settings", section: "general" });
  const expectedHistory = plain(groups.tab(right).history);
  released.resolve();
  assert.equal(await closing, true);
  assert.deepEqual(plain(groups.tab(right).history), expectedHistory);
  assert.equal(tabs.closed.at(-1).history.back.at(-1).kind, "project");
  assert.deepEqual(groups.all(), [right]);
  assert.equal(groups.owner(left), undefined);
  assert.equal(groups.forInstance("a"), undefined);
  assert.equal(right.hasUnsavedChanges, true, "an unaffected editor is never flushed");
  const unchanged = tabs;
  left.ctx.recordShellDeparture({ kind: "home" });
  assert.equal(tabs, unchanged, "late callbacks from removed groups are ignored");
  assert.equal(await groups.apply((state) => openTab(state, home("c"), 10)), true);
  assert.equal(rightFixture.state.storedDocuments.b, "draft b");
  assert.equal(await groups.apply((state) => moveTabToGroup(state, "b", "new-right", 11)), true);
  assert.equal(groups.all().length, 2);
  assert.equal(groups.all()[0], right);
  assert.equal(groups.all()[1].selected?.id, "b", "creating a group restores its moved tab");
  assert.equal(groups.all()[1].ctx.shownWebviewInstance, "b");
  const background = groups.all()[1];
  await groups.apply((state) => focusGroup(state, groups.owner(right).id, 12));
  await right.switchSection(right.section);
  assert.equal(right.currentShellLocation().kind, "home", "returning from Home cannot revive the other editor's entry");
  assert.equal(groups.get(tabs.activeGroupId), background);
  const restoring = deferred();
  const restored = deferred();
  const restore = background.restoreShellLocation.bind(background);
  background.restoreShellLocation = async (location) => {
    restoring.resolve();
    await restored.promise;
    return restore(location);
  };
  background.clearSelection();
  const restorePending = groups.restore(groups.owner(background).id);
  await restoring.promise;
  const otherGroup = groups.owner(right).id;
  await groups.apply((state) => focusGroup(state, otherGroup, 12));
  restored.resolve();
  await restorePending;
  assert.equal(tabs.activeGroupId, otherGroup);
  assert.equal(background.selected?.id, "b");
  assert.equal(right.currentShellLocation().kind, "home");

  // A wiki link owned by the other group must redirect before asking to leave or inserting a tab.
  const unexpectedNavigation = async () => assert.fail("a refused new tab should not navigate");
  const oldTabs = tabs.groups.map((group) => group.tabs.map((tab) => tab.id));
  const oldHistories = histories();
  right.flushAutoSave = async () => assert.fail("wiki redirect must precede leave guards");
  assert.equal(await groups.openNewTab(right, "wiki", { entityId: "b" }, unexpectedNavigation), null);
  assert.equal(groups.get(tabs.activeGroupId), background);
  assert.deepEqual(
    tabs.groups.map((group) => group.tabs.map((tab) => tab.id)),
    oldTabs,
  );
  assert.deepEqual(histories(), oldHistories);
  // The destination can also become live while the originating editor is saving.
  await groups.apply((state) => focusGroup(state, otherGroup, 13));
  background.projectHomeOpen = true;
  const wikiSave = deferred();
  right.flushAutoSave = () => wikiSave.promise;
  const opening = groups.openNewTab(right, "pending-wiki", { entityId: "b" }, unexpectedNavigation);
  background.projectHomeOpen = false;
  wikiSave.resolve(true);
  assert.equal(await opening, null);
  assert.equal(groups.get(tabs.activeGroupId), background);
  assert.equal(findTab(tabs, "pending-wiki"), null);
  assert.deepEqual(histories(), oldHistories);
  right.flushAutoSave = save[1];

  // Simulate a dirty Fields & Types panel that stays mounted until settings close.
  await groups.apply((state) => focusGroup(state, otherGroup, 14));
  right.projectHomeOpen = false;
  right.showSettings = true;
  right.settingsSurface = "project";
  right.projectSection = "fields";
  let prompts = 0;
  let approve = false;
  canLeaveSettings = async () => {
    prompts++;
    return approve;
  };
  right.ctx.dismissSettings = async () => {
    if (right.showSettings && !(await canLeaveSettings())) return false;
    right.showSettings = false;
    return true;
  };
  const beforeCancel = tabs;
  assert.equal(await groups.openNewTab(right, "cancelled", {}, unexpectedNavigation), null);
  assert.equal(prompts, 1);
  assert.equal(tabs, beforeCancel);
  assert.equal(right.showSettings, true);
  prompts = 0;
  approve = true;
  const origin = await groups.openNewTab(right, "new-home", {}, right.openProjectHome);
  assert.equal(origin.location.kind, "project");
  assert.equal(prompts, 1, "Home must not re-prompt after approving the tab change");
  assert.equal(right.currentShellLocation().kind, "home");
  assert.equal(groups.tab(right).id, "new-home");
  assert.equal(findTab(tabs, origin.id).tab.location.section, "fields");

  // Opening to the side guards only the destination, including when it's folded.
  const destination = background;
  const source = right;
  source.flushAutoSave = async () => assert.fail("the initiating editor stays live");
  const oldSide = tabs;
  destination.flushAutoSave = async () => false;
  assert.equal(await groups.openToSide(source, "refused", "a", unexpectedNavigation), false);
  assert.equal(tabs, oldSide);
  const delayed = deferred();
  destination.flushAutoSave = () => delayed.promise;
  const pendingSide = groups.openToSide(source, "late", "a", unexpectedNavigation);
  source.projectHomeOpen = false;
  source.selected = rightFixture.state.entities.find((entity) => entity.id === "a");
  delayed.resolve(true);
  assert.equal(await pendingSide, false, "the source acquired the entry during the destination save");
  assert.equal(findTab(tabs, "late"), null);
  assert.equal(await groups.openToSide(source, "duplicate", "a", unexpectedNavigation), false);
  assert.equal(await groups.openToSide(source, "peer", "b", unexpectedNavigation), false);
  assert.equal(groups.get(tabs.activeGroupId), destination);
  tabs = focusGroup(tabs, groups.owner(source).id);
  destination.flushAutoSave = async () => true;
  const count = groups.owner(destination).tabs.length;
  const prior = groups.tab(source).id;
  assert.equal(
    await groups.openToSide(source, "side", undefined, async (target) => {
      assert.equal(target, destination);
      assert.equal(target.selected, null);
      await target.switchSection("lore");
    }),
    true,
  );
  assert.equal(groups.owner(destination).tabs.length, count + 1);
  assert.equal(activeTab(tabs).id, "side");
  assert.equal(source.selected.id, "a");
  assert.equal(groups.tab(source).id, prior);
  assert.equal(groups.all().length, 2);
  groups.destroy();

  tabs = createTabsState(home("start"), "main", 1);
  groups.install(tabs);
  const initialStore = groups.get("main");
  initialStore.flushAutoSave = async () => assert.fail("opening a second group should not leave the first");
  assert.equal(
    await groups.openToSide(initialStore, "created", "b", async (target) => {
      assert.notEqual(target, initialStore);
      await target.switchSection("lore");
      await target.selectEntity(rightFixture.state.entities.find((entity) => entity.id === "b"));
    }),
    true,
  );
  assert.equal(groups.all().length, 2);
  assert.equal(activeTab(tabs).location.entityId, "b");
  assert.equal(groups.tab(initialStore).id, "start");
  assert.equal(groups.get(tabs.activeGroupId).selected.id, "b");
  groups.destroy();
}

// Tauri maps top-level argument names to camelCase. A snake_case revision silently disables conflict detection.
{
  const { project } = await import("../src/lib/project/client.ts");
  const calls = [];
  window.__TAURI_INTERNALS__ = {
    invoke: async (cmd, args) => {
      calls.push({ cmd, args });
    },
  };
  try {
    const options = { expectedRevision: "loaded-revision", requestId: "request-id" };
    const document = { entity_id: "a", body: "draft", format: "markdown" };
    await project.saveEntry({ document, fields: [] }, options);
    await project.saveDocument("a", "draft", "markdown", options);
    assert.deepEqual(calls, [
      { cmd: "project_save_entry", args: { input: { document, fields: [] }, ...options } },
      { cmd: "project_save_document", args: { input: document, ...options } },
    ]);
    await project.saveEntry({ document, fields: [] });
    await project.saveDocument("a", "draft");
    assert.equal(calls[2].args.expectedRevision, "", "first entry save requires absence");
    assert.equal(calls[3].args.expectedRevision, "", "first document save requires absence");
    await project.entrySaveReceipt(options.requestId);
    assert.deepEqual(calls[4], { cmd: "project_entry_save_receipt", args: { requestId: options.requestId } });
  } finally {
    delete window.__TAURI_INTERNALS__;
  }
}

// Each mounted vector editor releases only its own registration, including stale cleanup after a remount.
{
  const a = createFixture(),
    b = createFixture({ keepStorage: true });
  const saved = [];
  function mount(fixture, id) {
    const store = fixture.store;
    store.selected = entity(id, { entity_type: "daena.maps:world-map" });
    store.sandboxView = { renderer: "maps" };
    store.mapsEditorMode = "vector";
    store.mapSaveStates = { [id]: { status: "dirty", detail: null } };
    let dirty = true;
    return store.vectorSession.registerNativeVectorSession({
      save: async () => {
        saved.push(id);
        dirty = false;
        store.mapSaveStates[id].status = "saved";
      },
      isDirty: () => dirty,
      teardown: () => {},
    });
  }
  const stale = mount(a, "first");
  const unmountB = mount(b, "second");
  const unmountA = mount(a, "current");
  stale();
  unmountB();
  assert.equal(b.store.vectorSession.current, null);
  assert.equal(await a.store.resolveDirtyMapSession(), true);
  assert.deepEqual(saved, ["current"]);
  unmountA();
  const answer = deferred();
  a.ctx.saveDiscardDialog = () => answer.promise;
  const old = mount(a, "old");
  const leave = a.store.resolveDirtyMapSession();
  old();
  mount(a, "new");
  answer.resolve("save");
  assert.equal(await leave, false, "a delayed dialog must not save the next editor");
  assert.deepEqual(saved, ["current"]);
  a.store.destroy();
  b.store.destroy();
}

console.log("location store checks passed");

{
  const { store } = createFixture();
  assert.equal(store.groupExpanded("event", 7, true), true);
  assert.equal(store.groupExpanded("event", 7, false), false);
  store.toggleGroup("event", true);
  const location = store.currentWorkspaceCollectionLocation();
  const next = createFixture().store;
  await next.applyWorkspaceCollectionLocation(location);
  assert.equal(next.groupExpanded("event", 7, true), false);
  next.toggleGroup("event", false);
  assert.equal(next.groupExpanded("event", 15, false), true);
  next.destroy();
  store.destroy();
}
