import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { stripTypeScriptTypes } from "node:module";
import vm from "node:vm";
import { Window } from "happy-dom";
import { compareRuntimeTimestamps } from "../src/lib/date.ts";
import { populationError } from "../src/lib/lore/place.ts";
import { en } from "../src/lib/i18n/en.ts";
import { workspaceModuleId } from "../src/lib/modules/workspace.ts";
import * as tabs from "../src/lib/navigation/tabs.ts";
import { shellHistoryBack, shellHistoryForward } from "../src/lib/navigation/history.ts";
import { observeModalDialogs } from "../src/lib/shell/modal-dialogs.ts";
import { focusTabControl } from "../src/lib/shell/tab-strip-focus.svelte.ts";
import { createFieldChanged, isCreateValuePopulated } from "../src/lib/shell/create-form-values.ts";

// Exercise the page's private routing functions with controlled stores and IPC.
const page = await readFile(new URL("../src/routes/+page.svelte", import.meta.url), "utf8");
function shell(names, overrides) {
  const context = {
    ...tabs,
    shellHistoryBack,
    shellHistoryForward,
    ready: true,
    projectStatusEpoch: 0,
    closingWebviews: false,
    projectTransitionBusy: false,
    calendarDefinitions: {},
    populationError,
    $messages: en,
    $ui: (source, ...values) =>
      source.replace(/\{(\d+)\}/g, (token, index) => (index < values.length ? String(values[index] ?? "") : token)),
    shellNavigationBusy: false,
    modalOverlayOpen: false,
    dismissTransientMenus: () => false,
    ...overrides,
  };
  for (const name of names) {
    const source = page.match(new RegExp("\\n(?:async )?function " + name + "\\([\\s\\S]*?\\n\\}"))[0];
    vm.runInNewContext(stripTypeScriptTypes(source), context);
  }
  return context;
}

// A required field can hold a false or zero value. Defaults alone are safe to discard.
{
  const template = { fields: { status: "idea" }, document: "Initial text" };
  const route = shell(["missingRequiredValues", "hasCreateValues"], {
    name: "",
    selectedCreateOption: () => ({ template }),
    createFieldsFor: () => [
      { field: { type: "enum", key: "status" } },
      { field: { type: "number", key: "pages" }, required: true },
      { field: { type: "boolean", key: "complete" }, required: true },
    ],
    createDocumentBody: template.document,
    createFieldValues: { status: "idea", pages: "  ", complete: false },
    createFieldChanged,
    isCreateValuePopulated,
  });
  assert.equal(route.hasCreateValues(), false);
  assert.equal(route.missingRequiredValues({ template }), true);
  route.createFieldValues.status = "draft";
  assert.equal(route.hasCreateValues(), true);
  route.createFieldValues.pages = 0;
  assert.equal(route.missingRequiredValues({ template }), false);
  assert.equal(isCreateValuePopulated([]), false);
}

// Restoring a calendar must refresh open editors as well as collection pages.
{
  const calls = [];
  const route = shell(["handleArchiveChanged"], {
    projectInfo: { root: "p" },
    project: { listEntities: async () => [] },
    entities: [],
    ensureCalendarCache: async (force) => calls.push(force),
    locations: { all: () => [{ bumpCollectionRefresh: () => calls.push("collection") }] },
    refreshArchivedCount: async () => {},
  });
  await route.handleArchiveChanged();
  assert.deepEqual(calls, [true, "collection"]);
}

// Sort all active entries at full timestamp precision before taking six.
{
  const entities = Array.from("ABCDEFGZ", (id, index) => ({
    id,
    updated_at: String(1800000000000000000n + BigInt(index)),
  }));
  entities.push({ id: "archived", updated_at: "1900000000000000000", deleted: true });
  const route = shell(["recentlyUpdatedEntities"], { entities, compareRuntimeTimestamps });
  assert.equal(
    route
      .recentlyUpdatedEntities()
      .map((item) => item.id)
      .join(""),
    "ZGFEDC",
  );
  entities[0].updated_at = "1800000000000000008";
  assert.equal(
    route
      .recentlyUpdatedEntities()
      .map((item) => item.id)
      .join(""),
    "AZGFED",
  );
}

// Home keeps the same template identities in both states, even with reordered or renamed modules.
{
  const template = (id, name, module = "lore") => ({
    id,
    name,
    entityType: "daena." + module + ":" + id,
    description: "Bundled",
  });
  const lore = {
    id: "daena.lore",
    enabled: true,
    templates: [template("place", "Place"), { ...template("person", "NPC"), description: "Author copy" }],
  };
  const writing = { id: "daena.writing", enabled: true, templates: [template("manuscript", "Manuscript", "writing")] };
  const people = [];
  const route = shell(["createOptions", "homeCreation", "templateActionName", "canLinkPersonFromWriting"], {
    modules: [lore, writing],
    $manifestText: (module) => module,
    entities: people,
    PERSON_TYPE: "daena.lore:person",
    isManuscriptType: (type) => type === "daena.writing:manuscript",
    isBundledLabel: (_module, _kind, _id, label) => !["NPC", "Author copy"].includes(label),
    $displayLanguage: "en",
    iconForCreateOption: () => ({}),
    templateName: ({ template }) => template.name,
    templateDescription: ({ template }) => template.description,
  });
  const start = route.homeCreation();
  assert.equal(start.shortcuts.map((item) => item.label).join(), "New manuscript,New NPC,New place");
  assert.equal(start.templates.map((item) => item.name).join(), "Place,NPC,Manuscript");
  assert.equal(start.shortcuts[1].key, "daena.lore:person");
  assert.equal(start.shortcuts[1].description, "Author copy");
  assert.equal(start.canLinkPerson, false);
  people.push({ entity_type: "daena.lore:person", deleted: true });
  assert.equal(route.homeCreation().canLinkPerson, false);
  people[0].deleted = false;
  assert.equal(route.homeCreation().canLinkPerson, true);
  lore.enabled = false;
  assert.equal(route.homeCreation().shortcuts.length, 1);
  assert.equal(route.homeCreation().canLinkPerson, false);
  writing.templates = [{ ...writing.templates[0], id: "custom", name: "My draft" }];
  assert.equal(route.homeCreation().hasTemplates, true);
  assert.equal(route.homeCreation().shortcuts.length, 0);
  writing.templates = [];
  assert.equal(route.homeCreation().hasTemplates, false);
}

// A Home tab may cover any section. Use the destination entry's own workspace on every path.
{
  const calls = [];
  const home = { projectHomeOpen: true, selectSearchResult: (entry) => calls.push(["here", entry.id]) };
  const target = { selectSearchResult: (entry) => calls.push(["target", entry.id]) };
  const route = shell(["openEntityWithIntent"], {
    locations: { redirectEntry: () => false },
    openInNewTab: (open, { group, destination, entityId }, source) => {
      assert.equal(source, home);
      calls.push([group, destination, entityId]);
      open(target);
    },
  });
  for (const intent of ["current", "side", "new-tab"]) route.openEntityWithIntent({ id: "a" }, intent, home);
  assert.deepEqual(calls, [
    ["here", "a"],
    ["other", "search", "a"],
    ["target", "a"],
    ["same", "search", "a"],
    ["target", "a"],
  ]);
}

// Only a matching Language view can request the native save dialog. Export every page, including homonyms.
{
  const calls = [];
  const route = shell(["exportSelectedLexicon"], {
    exportingLexicon: false,
    projectInfo: { root: "p" },
    sectionEnabled: () => true,
    languageManifestJson: {},
    buildModuleContext: () => ({
      records: {
        list: async (key, id, { offset }) => {
          calls.push([key, id, offset]);
          return Array.from({ length: offset ? 2 : 100 }, () => ({ value: { lemma: "nara" } }));
        },
      },
    }),
    normalizeLexeme: (value) => value,
    lexiconExport: (name, words) => JSON.stringify({ name, words }),
    project: {
      saveLexiconJson: async (json) => {
        calls.push(JSON.parse(json).words.length);
        return false;
      },
    },
    friendlyError: (e) => {
      throw e;
    },
  });
  const store = { selected: { id: "lang", name: "Dune" }, section: "language" };
  await route.exportSelectedLexicon(store, "other");
  assert.deepEqual(calls, []);
  await route.exportSelectedLexicon(store, "lang");
  assert.deepEqual(calls, [["lexemes", "lang", 0], ["lexemes", "lang", 100], 102]);
  assert.equal(route.exportingLexicon, false);
}

// The author must see the inventory omissions before accepting and after the new project loads.
for (const approved of [false, true]) {
  const calls = [];
  const omission = "Missing files (1). entities/mira/entity.json";
  const route = shell(["openExistingProject"], {
    Error,
    project: {
      openDirectory(path) {
        calls.push(path);
        if (path === "original") throw new Error("Portable recovery available. " + omission);
      },
      recoverPortableCopy: () => "Recovered-copy",
    },
    confirmDialog({ message }) {
      assert.ok(message.includes(omission));
      return approved;
    },
    resetProjectSessionState() {
      assert.ok(approved);
    },
    finishOpening() {
      route.error = "";
    },
  });
  if (approved) {
    await route.openExistingProject("original");
    assert.ok(route.error.includes(omission));
    assert.ok(route.error.includes("Recovered-copy"));
    assert.deepEqual(calls, ["original", "Recovered-copy"]);
  } else {
    await assert.rejects(route.openExistingProject("original"), /Portable recovery/);
    assert.deepEqual(calls, ["original"]);
  }
}

// Tree opens the person from the invoking group, which may not be the root.
for (const scenario of ["open", "save refused", "leave refused", "redirect"]) {
  const tree = {
    kind: "workspace",
    section: "houses",
    view: "tree",
    entityId: "root",
    moduleState: { selectedPersonId: "parent", viewport: { x: 12, y: 20 } },
  };
  let current = tree;
  const history = { back: [], forward: [] };
  const store = {
    currentShellLocation: () => current,
    flushAutoSave: async () => scenario !== "save refused",
    leavePluginView: async () => scenario !== "leave refused",
    showEntryWorkspace: (section) => (current = { kind: "workspace", section, view: "library" }),
    selectEntity: async (entity, record = true) => {
      if (record) history.back.push(current);
      current = { ...current, entityId: entity.id };
    },
  };
  const route = shell(["openTreePerson"], {
    entities: [{ id: "parent" }],
    locations: { redirectEntry: () => scenario === "redirect" },
    recordShellDeparture: (departure, owner) => {
      assert.equal(owner, store);
      history.back.push(departure);
    },
  });
  await route.openTreePerson("parent", store);
  if (scenario === "open") {
    assert.deepEqual(history.back, [tree]);
    assert.deepEqual(current, { kind: "workspace", section: "lore", view: "library", entityId: "parent" });
    const back = shellHistoryBack(history, current);
    assert.equal(back.target, tree);
    assert.equal(shellHistoryForward(back.history, tree).target, current);
  } else {
    assert.equal(current, tree);
    assert.deepEqual(history.back, []);
  }
}

// Exploring the example must never close or seed an author project.
for (const scenario of ["cancel", "collision", "open", "already open"]) {
  const calls = [];
  const route = shell(["exploreEldermere", "runProjectTransition"], {
    ready: scenario === "already open",
    projectTransitionBusy: false,
    friendlyError: String,
    project: {
      pickDirectory: async () => {
        calls.push("pick");
        return scenario === "cancel" ? null : "/examples";
      },
      createExampleCopy: async (parent) => {
        calls.push(parent);
        if (scenario === "collision") throw new Error("occupied");
        return parent + "/Eldermere";
      },
    },
    openExistingProject: async (path) => calls.push(path),
  });
  await route.exploreEldermere();
  assert.deepEqual(
    calls,
    {
      cancel: ["pick"],
      collision: ["pick", "/examples"],
      open: ["pick", "/examples", "/examples/Eldermere"],
      "already open": [],
    }[scenario],
  );
  assert.equal(route.projectTransitionBusy, false);
  if (scenario === "collision") assert.match(route.error, /occupied/);
}

// Locating a recent project must keep the old shortcut until an identity-checked open succeeds.
for (const scenario of ["cancel", "remove", "picker cancelled", "locate", "replaced", "legacy", "locked"]) {
  const calls = [];
  const recent = { name: "Atlas", root: "/old", projectId: scenario === "legacy" ? undefined : "atlas" };
  const route = shell(
    [
      "openRecentProject",
      "switchProjectDirectory",
      "runProjectTransition",
      "openExistingProject",
      "rememberProject",
      "removeRecentProject",
    ],
    {
      Error,
      projectInfo: null,
      recentProjects: [recent, { root: "/other", name: "Other" }],
      persistRecentProjects(next) {
        route.recentProjects = next;
      },
      friendlyError: (error) => error.message,
      rawErrorMessage: (error) => error.message,
      project: {
        inspectDirectory(path, create) {
          assert.equal(create, false);
          if (path === "/old" && scenario === "replaced") return "other";
          if (path === "/old" && scenario !== "legacy") throw new Error("Project folder not found.");
          return "atlas";
        },
        pickDirectory() {
          return scenario === "picker cancelled" ? null : "/new";
        },
        openDirectory(path, id) {
          calls.push("open");
          assert.equal(id, "atlas");
          if (scenario === "locked") throw new Error("locked");
          return { root: path, name: "Atlas", projectId: id };
        },
      },
      recentProjectDialog(title, message) {
        assert.equal(title, scenario === "replaced" ? "Different project found" : "Project folder not found");
        assert.match(message, /Atlas/);
        assert.match(message, /\/old/);
        return scenario === "cancel" ? null : scenario === "remove" ? "remove" : "locate";
      },
      prepareProjectClose() {
        calls.push("guard");
        return true;
      },
      resetProjectSessionState() {
        calls.push("reset");
      },
      finishOpening(info, from) {
        route.rememberProject(info, from);
      },
    },
  );
  await route.openRecentProject("/old");
  if (["cancel", "remove", "picker cancelled"].includes(scenario)) {
    assert.deepEqual(calls, []);
    assert.equal(route.recentProjects[0].root, scenario === "remove" ? "/other" : "/old");
  } else if (scenario === "locked") {
    assert.deepEqual(calls, ["guard", "open"]);
    assert.equal(route.recentProjects[0].root, "/old");
    assert.equal(route.error, "locked");
  } else {
    assert.deepEqual(calls, ["guard", "open", "reset"]);
    assert.equal(route.recentProjects.length, 2);
    assert.equal(route.recentProjects[0].projectId, "atlas");
    assert.equal(route.recentProjects[0].root, scenario === "legacy" ? "/old" : "/new");
  }
}

for (const intent of ["create", "open"]) {
  const route = shell(["pickAndOpenProject", "switchProjectDirectory"], {
    project: {
      pickDirectory: () => "/unrelated",
      inspectDirectory(path, create) {
        assert.equal(create, intent === "create");
        throw new Error("invalid destination");
      },
    },
    friendlyError: (error) => error.message,
    prepareProjectClose() {
      assert.fail("invalid target must not disturb editors");
    },
  });
  await route.pickAndOpenProject(intent);
  assert.equal(route.error, "invalid destination");
}

// A final checkpoint notification and a delayed status read can straddle project.close().
{
  let reads = 0;
  let rejectRead;
  const route = shell(["loadProjectStatus", "runProjectTransition", "checkpointStatusChanged"], {
    refreshProjectStatus: () => route.loadProjectStatus(false),
    project: {
      info: () =>
        new Promise((_, reject) => {
          reads++;
          rejectRead = reject;
        }),
    },
    friendlyError: String,
  });
  const pending = route.loadProjectStatus(false);
  route.closingWebviews = true;
  await route.runProjectTransition("Opening", async () => {
    route.checkpointStatusChanged();
  });
  rejectRead(new Error("no project is open"));
  await pending;
  assert.equal(reads, 1);
  assert.equal(route.error, "");
  const fresh = route.loadProjectStatus(false);
  rejectRead(new Error("read failed"));
  await fresh;
  assert.match(route.error, /read failed/);
}

// A native checkpoint can fail after the editor guards approve departure.
// Keep the active session usable and allow a second attempt.
for (const name of ["closeProject", "openRecentProject", "pickAndOpenProject", "restoreRecoveryBackup"]) {
  const calls = [];
  let fail = true;
  async function attempt() {
    calls.push("attempt");
    if (fail) throw new Error("checkpoint failed");
  }
  const route = shell([name, "switchProjectDirectory", "openExistingProject", "runProjectTransition"], {
    Error,
    projectTransitionBusy: false,
    projectInfo: { root: "/active" },
    recentProjects: [],
    friendlyError: String,
    prepareProjectClose: async () => (route.closingWebviews = true),
    project: {
      close: attempt,
      openDirectory: attempt,
      restoreRecoveryBackup: attempt,
      pickDirectory: async () => "/next",
      inspectDirectory: async () => "next-id",
    },
    resetProjectSessionState: () => calls.push("reset"),
    finishOpening: () => calls.push("open"),
  });
  const result = await route[name]("open");
  if (name === "restoreRecoveryBackup") assert.equal(result, false);
  assert.match(route.error, /checkpoint failed/);
  assert.equal(route.closingWebviews, false);
  assert.deepEqual(calls, ["attempt"]);
  fail = false;
  await route[name]("open");
  assert.deepEqual(calls.slice(0, 3), ["attempt", "attempt", "reset"]);
}

for (const section of ["language", "writing"]) {
  const route = shell(["defaultCreateOption", "openContextualCreate", "openFocusedCreate"], {
    workspaceModuleId,
    loc: { section },
    focusedLocation: () => ({ section }),
    activeCollectionTab: () => ({ entityTypes: ["manuscript"] }),
    createOptions: () => [{ key: "house", module: { id: "daena.houses" }, template: { entityType: "house" } }],
    openCreateForm: () => assert.fail("never fall back to House"),
    error: "",
  });
  route.openContextualCreate();
  assert.match(route.error, /Extensions/);
  route.error = "";
  route.openFocusedCreate("missing");
  assert.match(route.error, /unavailable/);
}

{
  const route = shell(["createWithOption"], {
    chronologyRangeError: () => "",
    projectDiagnostics: [],
    createBusy: false,
  });
  const option = { module: { enabled: true }, template: { entityType: "daena.lore:place" } };
  assert.equal(await route.createWithOption(option, "Haven", { population: "-42" }, "", {}), false);
  for (const value of [0, "0", "", undefined, 200])
    assert.equal(populationError(option.template.entityType, value), "");
  assert.equal(populationError("custom:place", -42), "");
}

// A pending review or a new warning during the save leaves creation available to retry.
for (const alreadyBlocked of [true, false]) {
  const route = shell(["createWithOption", "reviewDuringCreation"], {
    chronologyRangeError: () => "",
    projectDiagnostics: alreadyBlocked ? ["pending"] : [],
    createBusy: false,
    name: "Chapter Two",
    createFieldValues: { parent: ["book"] },
    showCreateForm: true,
    createDialogView: "form",
    createMoreDetailsOpen: true,
    selectedCreateOption: () => ({}),
    focusedLocation: () => ({}),
    importPortableCheckpoint: async () => {
      route.showCreateForm = false;
      route.createDialogView = "templates";
    },
  });
  const owner = {
    currentShellLocation: () => ({}),
    flushAutoSave: async () => {
      route.projectDiagnostics = ["pending"];
      return true;
    },
  };
  assert.equal(
    await route.createWithOption(
      { module: { enabled: true }, template: { entityType: "daena.writing:manuscript" } },
      route.name,
      route.createFieldValues,
      "",
      owner,
    ),
    false,
  );
  await route.reviewDuringCreation();
  assert.equal(route.showCreateForm, true);
  assert.equal(route.name, "Chapter Two");
  assert.equal(route.createDialogView, "form");
  assert.deepEqual(route.createFieldValues.parent, ["book"]);
}
assert.match(page, /Creation is paused[\s\S]*reviewDuringCreation/);
assert.match(
  page,
  /disabled=\{createBusy\s*\|\|\s*!name.trim\(\)\s*\|\|\s*!createOption\s*\|\|\s*projectDiagnostics.length > 0/,
);

// A watcher diagnostic can block the two editor groups. Only release the
// portable guard while saving their drafts, then require a reviewed choice.
for (const scenario of ["refused", "cancel", "new-input", "local", "external"]) {
  const calls = [];
  const route = shell(["importPortableCheckpoint", "runProjectTransition"], {
    projectTransitionBusy: false,
    savingDraftsForReview: false,
    projectDiagnostics: ["external edit"],
    friendlyError: String,
    prepareProjectClose: async () => {
      assert.equal(route.savingDraftsForReview, true);
      calls.push("guard");
      return scenario !== "refused";
    },
    locations: { draftsClean: () => scenario !== "new-input" },
    project: {
      reviewCheckpoint: () => {
        assert.equal(route.savingDraftsForReview, false);
        calls.push("review");
        return { token: "reviewed" };
      },
      resolveCheckpoint: (token, choice) => {
        assert.equal(token, "reviewed");
        calls.push(choice);
        return ["/copies", null];
      },
    },
    resetProjectSessionState: () => calls.push("reset"),
    finishOpening: () => calls.push("reopen"),
    refreshProjectStatus: () => calls.push("refresh"),
  });
  const operation = route.importPortableCheckpoint();
  await new Promise((resolve) => setImmediate(resolve));
  if (scenario !== "refused")
    route.checkpointPrompt.choose(scenario === "cancel" ? null : scenario === "local" ? "local" : "external");
  await operation;
  const expected = {
    refused: ["guard"],
    cancel: ["guard", "review"],
    "new-input": ["guard", "review"],
    local: ["guard", "review", "local", "refresh"],
    external: ["guard", "review", "external", "reset", "reopen"],
  };
  assert.deepEqual(calls, expected[scenario]);
  assert.equal(route.savingDraftsForReview, false);
  assert.equal(route.projectDiagnostics.length, ["local", "external"].includes(scenario) ? 0 : 1);
}

const window = new Window();
const { document } = window;
Object.assign(globalThis, { document, Element: window.Element, MutationObserver: window.MutationObserver });
{
  const calls = [];
  const route = shell(["runShellShortcut", "openQuickOpen"], {
    isTabShortcut: (key) => key.startsWith("tab-"),
    runTabShortcut: (key) => calls.push(key),
    quickOpenOpen: false,
    closeQuickOpen: () => (route.quickOpenOpen = false),
    openCreationMenu: () => calls.push("create"),
  });
  const stop = observeModalDialogs(document.body, (open) => (route.modalOverlayOpen = open));
  assert.match(page, /const modalOverlayOpen = \$derived\(\s*renderedModalOpen \|\|/);
  document.body.innerHTML = '<div><div role="dialog" aria-modal="true"><input></div></div>';
  await window.happyDOM.waitUntilComplete();
  route.runShellShortcut("tab-close");
  route.runShellShortcut("quick-open");
  route.runShellShortcut("create");
  assert.equal(route.quickOpenOpen, false);
  assert.deepEqual(calls, []);
  document.body.firstChild.remove();
  await window.happyDOM.waitUntilComplete();
  route.runShellShortcut("tab-close");
  route.runShellShortcut("create");
  assert.deepEqual(calls, ["tab-close", "create"]);
  route.runShellShortcut("quick-open");
  assert.equal(route.quickOpenOpen, true);
  route.modalOverlayOpen = true;
  route.runShellShortcut("quick-open");
  assert.equal(route.quickOpenOpen, false, "Quick Open still toggles itself closed");
  stop();
}

const home = (id) => ({ id, title: id, location: { kind: "home" }, icon: { kind: "home" } });
{
  const state = tabs.openTab(tabs.createTabsState(home("a"), "main", 1), home("b"), 2);
  const loc = { openProjectHome: () => {}, currentShellLocation: () => ({ kind: "home" }) };
  const route = shell(
    ["captureTabStripFocus", "applyTabsChange", "openInNewTab", "closeShellTab", "switchToTab", "runTabShortcut"],
    {
      loc,
      focusedLocation: () => loc,
      crypto: { randomUUID: () => "new" },
      emptyShellNavigationHistory: () => ({ back: [], forward: [] }),
      snapshotActiveTab: () => route.shellTabs,
      publishTabs: (state) => (route.shellTabs = state),
      document,
      focusTabControl,
      tick: async () => {},
      shellTabs: state,
      shellLocationAvailable: () => true,
      homeNewTab: () => home("fallback"),
      locations: {
        async openNewTab(store, id, options, navigate) {
          const source = tabs.activeTab(route.shellTabs);
          const button = document.createElement("button");
          button.id = "shell-tab-" + id;
          button.setAttribute("role", "tab");
          document.querySelector(".tab-strip").append(button);
          this.apply((state) => tabs.openTab(state, home(id), 3, options));
          await navigate();
          return source;
        },
        setHistory: () => {},
        apply(change) {
          route.shellTabs = change(route.shellTabs);
          for (const el of document.querySelectorAll('[role="tab"]')) {
            const id = el.id.slice("shell-tab-".length);
            if (!tabs.findTab(route.shellTabs, id)) el.remove();
            else el.setAttribute("aria-selected", String(tabs.activeTab(route.shellTabs).id === id));
          }
          return true;
        },
      },
    },
  );
  document.body.innerHTML =
    '<div class="tab-strip"><button role="tab" id="shell-tab-a"></button><button role="tab" id="shell-tab-b"></button></div>';
  document.getElementById("shell-tab-b").focus();
  route.runTabShortcut("tab-next");
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(document.activeElement.id, "shell-tab-a");
  await route.closeShellTab("a");
  assert.equal(document.activeElement.id, "shell-tab-b");
  route.runTabShortcut("tab-new");
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(document.activeElement.id, "shell-tab-new");
  await route.closeShellTab("new");
  const editor = document.createElement("input");
  document.body.append(editor);
  await route.openInNewTab(() => editor.focus(), { dedupe: false });
  assert.equal(document.activeElement, editor, "a new tab must not pull focus out of an editor");
  document.body.replaceChildren();
}
await window.happyDOM.close();

for (const target of [
  { kind: "settings", section: "general" },
  { kind: "project", section: "extensions" },
]) {
  // A rail action chooses a group for a new tab, but reuses an existing singleton.
  for (const intent of ["current", "new-tab", "side"]) {
    const calls = [];
    let state = tabs.createTabsState(home("source"), "main", 1);
    const route = shell(["openAdministrationFromRail", "openSettingsTab", "openProjectCenterTab"], {
      loc: { currentShellLocation: () => ({ kind: "home" }) },
      snapshotActiveTab: () => state,
      openInNewTab: (navigate, options) => navigate(options?.group ?? "same"),
      moveToSide: (id) => calls.push("move " + id),
      openSettings: (section, group) => calls.push(["settings", section, group]),
      openProjectCenter: (section, group) => calls.push(["project", section, group]),
      switchToTab: (id) => calls.push(id),
    });
    await route.openAdministrationFromRail(target.kind, intent);
    assert.deepEqual(calls.pop(), [
      target.kind,
      target.kind === "settings" ? "general" : "overview",
      intent === "side" ? "other" : "same",
    ]);
    state = tabs.openTabToSide(state, { ...home("existing"), location: target }, 2);
    state = tabs.activateTab(state, "source", 3);
    await route.openAdministrationFromRail(target.kind, intent);
    assert.deepEqual(calls.splice(0), ["existing"]);
    state = tabs.openTab(tabs.createTabsState({ ...home("existing"), location: target }, "main", 1), home("source"), 2);
    await route.openAdministrationFromRail(target.kind, intent);
    assert.deepEqual(calls, [intent === "side" ? "move existing" : "existing"]);
  }
  for (const direction of ["back", "forward"]) {
    const state = tabs.openTab(
      tabs.createTabsState({ ...home("existing"), location: target }, "main", 1),
      home("source"),
      2,
    );
    const source = tabs.activeTab(state);
    source.history[direction].push(target);
    const calls = [];
    const route = shell(["navigateShellHistory", "otherTabByIdentity"], {
      locations: { tab: () => source },
      snapshotActiveTab: () => state,
      shellLocationAvailable: () => true,
      switchToTab: (id) => {
        calls.push(id);
        return true;
      },
      openSettings: (section) => calls.push(section),
      openProjectCenter: (section) => calls.push(section),
    });
    await route.navigateShellHistory(direction, { currentShellLocation: () => source.location });
    assert.deepEqual(calls, ["existing", target.section]);
    assert.equal(source.history[direction][0], target);
  }
}

{
  const left = { selected: { name: "Left" }, isSaving: false, mapSaveStates: {} };
  let retries = 0;
  const right = { ...left, selected: { name: "Right" }, saveError: "disk full", flushAutoSave: () => retries++ };
  let focused = "left";
  const route = shell(["statusCenterIndicator", "statusCenterItems"], {
    loc: left,
    locations: { all: () => [left, right], get: (id) => (id === "left" ? left : right) },
    shellTabs: {
      groups: [
        { id: "left", activeTabId: "a" },
        { id: "right", activeTabId: "b" },
      ],
    },
    projectInfo: { root: "/project", sync: { state: "clean" } },
    $backupView: { root: "/project", running: false },
    backupSummary: (view) => ({ tone: view.running ? "busy" : "warning", needsAttention: !!view.error }),
    projectTransitionBusy: false,
    projectTransitionMessage: "",
    aiIndexBusy: false,
    moduleSchemaBusy: false,
    gitStatus: null,
    projectDiagnostics: [],
    focusShellGroup: (id) => (focused = id),
    statusCenterOpen: true,
  });
  const indicator = () => route.statusCenterIndicator(route.statusCenterItems());
  assert.equal(indicator().summary, "Needs attention");
  const item = route.statusCenterItems().find((item) => item.actionLabel === "Retry");
  assert.match(item.detail, /Right.*disk full/);
  item.onAction();
  assert.equal(focused, "right");
  assert.equal(retries, 1);
  right.saveError = "";
  right.hasPendingWritingDraft = true;
  focused = "left";
  const draft = route.statusCenterItems().find((item) => item.id === "save-b");
  assert.equal(indicator().summary, "Needs attention");
  assert.match(draft.detail, /Right.*Writing draft/);
  draft.onAction();
  assert.equal(focused, "right");
  assert.equal(retries, 2);
  right.hasPendingWritingDraft = false;
  route.projectInfo.sync = { state: "pending", dirty_count: 2 };
  route.gitStatus = { repository: true, canonical_changes: ["document.md"], unmerged_paths: [] };
  const row = (id) => route.statusCenterItems().find((item) => item.id === id);
  assert.equal(row("checkpoint").tone, "busy");
  assert.equal(row("snapshot").tone, "warning");
  assert.match(row("checkpoint").detail, /2 portable changes waiting to be written/);
  assert.match(row("snapshot").detail, /1 project change outside snapshots/);
  route.gitStatus.canonical_changes = [];
  assert.match(row("snapshot").detail, /0 project changes outside snapshots/);
  route.gitStatus.canonical_changes = ["document.md"];
  assert.equal(indicator().tone, "success");
  right.hasUnsavedChanges = true;
  assert.equal(indicator().summary, "Unsaved changes");
  right.saveValidation = { label: "Correct dates to save", message: "End date must be on or after the start date." };
  right.layout = { inspector: false };
  right.togglePanel = (pane) => {
    right.layout[pane] = !right.layout[pane];
  };
  focused = "left";
  const validation = row("save-b");
  assert.equal(indicator().summary, "Unsaved changes");
  assert.equal(validation.label, "Correct dates to save");
  assert.match(validation.detail, /Right.*End date/);
  assert.equal(validation.actionLabel, "Details");
  validation.onAction();
  assert.equal(focused, "right");
  assert.equal(right.layout.inspector, true);
  assert.equal(retries, 2, "validation opens Details without retrying");
  right.saveValidation = null;
  right.isSaving = true;
  assert.equal(indicator().summary, "Saving…");
  assert.equal(row("save-b").label, "Saving entry");
  right.isSaving = false;
  right.hasUnsavedChanges = false;
  right.saveInFlight = Promise.resolve(true);
  assert.equal(indicator().summary, "Saved locally");
  assert.equal(row("save-b").label, "Entry saved");
  route.$backupView.running = true;
  assert.equal(row("snapshot-backup").tone, "busy");
  assert.equal(indicator().tone, "success");
  route.$backupView.running = false;
  route.$backupView.error = "Backup failed";
  assert.equal(indicator().summary, "Needs attention");
  route.$backupView.error = "";
  route.gitStatus.unmerged_paths = ["document.md"];
  assert.equal(indicator().summary, "Needs attention");
  assert.match(row("snapshot").detail, /1 unresolved Git conflict\. Review it in Snapshots/);
  route.gitStatus.unmerged_paths.push("other.md");
  assert.match(row("snapshot").detail, /2 unresolved Git conflicts\. Review them in Snapshots/);
  route.gitStatus.unmerged_paths = [];
  route.projectInfo.sync.export_error = "Cannot write checkpoint";
  assert.equal(indicator().tone, "danger");
  route.projectInfo.sync.export_error = null;
  right.mapSaveStates = { map: { status: "saving" } };
  assert.equal(indicator().tone, "busy");
  right.mapSaveStates = { map: { status: "conflict" } };
  assert.equal(indicator().summary, "Needs attention");
}

{
  const calls = [];
  const store = {
    section: "lore",
    archivedReferences: [],
    currentShellLocation: () => ({ kind: "home" }),
    selectEntity: (entity) => calls.push(entity.id),
  };
  const route = shell(["openEntityById"], {
    projectTransitionBusy: false,
    closingWebviews: false,
    entities: [{ id: "link" }],
    projectInfo: { root: "fixture" },
    project: {},
    locations: { tab: () => ({ id: "source" }), redirectEntry: () => false },
    focusedLocation: () => store,
    openInNewTab: (navigate) => {
      calls.push("new");
      return navigate();
    },
  });
  for (const result of [null, { id: "link", deleted: true }, { id: "link" }]) {
    route.project.getEntity = async () => result;
    await route.openEntityById("link", store, false, true);
  }
  route.openProjectCenterTab = (section) => calls.push(section);
  store.archivedReferences = [{ id: "archived" }];
  route.project.getEntity = async () => null;
  await route.openEntityById("archived", store);
  assert.equal(calls.pop(), "archive");
  await route.openEntityById("missing", store);
  route.project.getEntity = async () => ({ id: "link" });
  const interrupted = route.openEntityById("link", store, false, true);
  route.modalOverlayOpen = true;
  await interrupted;
  route.modalOverlayOpen = false;
  const pending = route.openEntityById("link", store, false, true);
  store.currentShellLocation = () => ({ kind: "settings", section: "general" });
  await pending;
  assert.deepEqual(calls, ["new", "link"], "only a live destination from the original view creates a new tab");
}
{
  const writing = { ...home("writing"), location: { kind: "workspace", section: "writing" } };
  const extensions = { ...home("admin"), location: { kind: "project", section: "extensions" } };
  let state = tabs.createTabsState(extensions, "main", 1);
  state = tabs.openTab(state, writing, 2);
  state = tabs.setTabPinned(state, "writing", true);
  state = tabs.moveTabToGroup(state, "writing", "new-right", 3);
  state = tabs.focusGroup(state, "main", 4);
  state.closed.push({
    ...tabs.activeTab(state),
    id: "plugin",
    location: { kind: "plugin", key: "daena.writing:view" },
  });
  const confirmed = [{}];
  const route = shell(["pruneUnavailableShellTabs"], {
    workspaceModuleId,
    homeNewTab: () => home("fallback"),
    locations: {
      apply(change, stores) {
        assert.equal(stores, confirmed);
        const previous = state;
        state = change(state);
        return state !== previous;
      },
    },
  });
  assert.equal(await route.pruneUnavailableShellTabs("daena.writing", confirmed), true);
  assert.equal(
    await route.pruneUnavailableShellTabs("daena.writing", confirmed),
    true,
    "nothing to remove is a success",
  );
  assert.equal(state.groups.length, 1);
  assert.equal(tabs.activeTab(state).id, "admin");
  assert.equal(tabs.findTab(state, "writing"), null);
  assert.equal(state.closed.length, 0);
}
// Disable must preserve the original grants and leave the draft reachable on either failure.
for (const failure of ["save", "prune", null]) {
  const grants = ["entity.read"];
  const calls = [];
  const store = {
    section: "lore",
    flushAutoSave: async () => true,
    canLeaveLanguageSection: async () => true,
    resolveDirtyMapSession: async () => true,
  };
  const route = shell(["disableModule", "pruneUnavailableShellTabs"], {
    workspaceModuleId,
    projectTransitionBusy: false,
    closingWebviews: false,
    error: "",
    friendlyError: (e) => e.message,
    adminPlugins: [{ id: "daena.lore", grantedCapabilities: grants }],
    homeNewTab: () => home("home"),
    modules: [],
    locations: {
      all: () => [store],
      withConfirmedWebviews: async (affected, message, run) => run(),
      saveFrozenDrafts: async () => {
        calls.push("save");
        return failure !== "save";
      },
      apply(change) {
        const state = tabs.createTabsState(
          { ...home("entry"), location: { kind: "workspace", section: "lore" } },
          "main",
          1,
        );
        assert.notEqual(change(state), state);
        calls.push("prune");
        return failure !== "prune";
      },
    },
    project: {
      disableModule: async () => calls.push("disable"),
      enableModule: async (id, permissions) => {
        assert.equal(id, "daena.lore");
        assert.deepEqual(permissions, grants);
        calls.push("restore");
      },
      listModuleManifests: async () => [],
    },
    setAdminPluginEnabled: () => calls.push("disabled"),
    reconcileModules: async () => calls.push("reconcile"),
  });
  assert.equal(await route.disableModule("daena.lore"), !failure);
  assert.equal(route.shellNavigationBusy, false);
  if (failure) {
    assert.deepEqual(
      calls,
      failure === "save" ? ["disable", "save", "restore"] : ["disable", "save", "prune", "restore"],
    );
    assert.match(route.error, /re-enabled/);
  } else assert.deepEqual(calls, ["disable", "save", "prune", "disabled", "reconcile"]);
}
// A local install has no Discover card to fall back to if the project refresh fails.
{
  const installed = { id: "local.notes", version: "1.0.0", publisher: "Local", digest: "a".repeat(64) };
  let installs = 0;
  let failure = "admin";
  const route = shell(
    ["installFromPicker", "confirmReviewedInstall", "closeInstallReview", "refreshAdmin", "reloadExtensionState"],
    {
      loc: { showSettings: true, settingsSurface: "project", projectSection: "extensions" },
      friendlyError: (error) => error.message,
      collectInstalledThemePacks: () => [],
      applyCurrentAppearance() {},
      registryBusy: false,
      project: {
        pickPluginPackage: async () => "notes.daenaplugin",
        reviewPlugin: async () => ({ ...installed, pluginId: installed.id, name: "Notes" }),
        installPlugin: async () => {
          installs++;
          return installed;
        },
        adminView: async () => {
          if (failure === "admin") throw Error("Cannot list extensions");
          return { plugins: [installed], missing: [] };
        },
        listModuleManifests: async () => {
          if (failure === "modules") throw Error("Cannot list modules");
          return [installed];
        },
        pluginRegistryCatalog: async () => ({ cached: false }),
      },
    },
  );
  await route.installFromPicker();
  await route.confirmReviewedInstall();
  assert.equal(route.adminError, "Cannot list extensions");
  assert.equal(route.adminPlugins, null);
  assert.equal(route.extensionNotice.installed.digest, installed.digest);
  await route.installFromPicker();
  await route.closeInstallReview();
  assert.equal(route.adminError, "Cannot list extensions");
  assert.equal(route.extensionNotice.installed.id, installed.id);
  failure = "modules";
  await route.reloadExtensionState();
  assert.equal(route.adminError, "Cannot list modules");
  assert.equal(route.adminPlugins, null);
  failure = null;
  await route.reloadExtensionState();
  assert.equal(route.adminError, "");
  assert.equal(route.adminPlugins[0].id, installed.id);
  assert.equal(route.extensionNotice.installed.digest, installed.digest);
  assert.equal(installs, 1);
}
console.log("tab routing checks passed");
