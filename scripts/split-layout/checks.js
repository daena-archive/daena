import { createRawSnippet, mount, unmount, flushSync, tick } from "svelte";
import { initializePluginTheme } from "../../packages/modules/plugin-theme.ts";
import { applyPluginAppearance } from "../../packages/plugin-sdk/src/theme.ts";
import { applyThemePreference, resolveAppliedTokens } from "$lib/theme.ts";
import { applyYearPreset, emptyCalendarDefinition } from "../../packages/modules/timeline/src/calendar.ts";
import CalendarEditor from "../../packages/modules/timeline/src/CalendarEditor.svelte";
import { mountTimeline } from "../../packages/modules/timeline/src/index.ts";
import "vis-timeline/styles/vis-timeline-graph2d.min.css";
import Fixture from "./Fixture.svelte";
import DialogHost from "$lib/DialogHost.svelte";
import { confirmDialog, recentProjectDialog } from "$lib/dialogs.svelte.ts";
import { messages, setDisplayLanguage } from "$lib/i18n";
import { fromStore, get as readStore, writable } from "svelte/store";
import CollectionFixture from "./CollectionFixture.svelte";
import ExtensionsPanel from "$lib/plugins/ExtensionsPanel.svelte";
import ExtensionDialog from "$lib/plugins/ExtensionDialog.svelte";
import { CatalogRefresh } from "$lib/plugins/catalog-refresh.svelte.ts";
import notebook from "../../static/illustrations/notebook-compass.svg?inline";
import SandboxView from "$lib/plugins/SandboxView.svelte";
import { reserveMenuSpace } from "$lib/plugins/popover-overlap.ts";
import Settings from "$lib/SettingsView.svelte";
import { AppUpdates } from "$lib/app-updates.svelte.ts";
import AppSidebar from "$lib/shell/AppSidebar.svelte";
import Editor from "$lib/editor/RichTextEditor.svelte";
import MarkdownArticle from "$lib/markdown/MarkdownArticle.svelte";
import InspectorOverview from "$lib/shell/InspectorOverview.svelte";
import ProfileEditor from "$lib/lore/ProfileEditor.svelte";
import { BUNDLED_PROFILE_PRESET_SEEDS } from "$lib/lore/profilePresetSeed.ts";
import { bundledPresetDocument } from "$lib/lore/profilePresets.ts";
import GlobalToolbar from "$lib/shell/GlobalToolbar.svelte";
import QuickOpen from "$lib/shell/QuickOpen.svelte";
import ProjectHome from "$lib/shell/ProjectHome.svelte";
import TemplateGallery from "$lib/shell/TemplateGallery.svelte";
import WritingStart from "$lib/writing/WritingStart.svelte";
import MapCreationOptions from "$lib/maps/MapCreationOptions.svelte";
import Guide from "$lib/guides/WorkspaceGuide.svelte";
import { timelineGuideSteps } from "$lib/guides/timeline.ts";
import "$lib/shell/controls.css";

const person = { id: "m", name: "Mira Vale", type: "daena.lore:person", entity_type: "daena.lore:person" };
let nativeBounds;
let nativeVisible;
let profileRecords = [];
window.__TAURI_INTERNALS__ = {
  invoke: async (cmd, args) => {
    if (cmd === "plugin_mount_webview" || cmd === "plugin_resize_webview") nativeBounds = args.bounds;
    if (cmd === "plugin_set_webview_visible") nativeVisible = args.visible;
    if (cmd === "project_get_entity") return person;
    if (cmd === "trusted_module_rpc" && args.method === "record.list" && args.payload.collection === "profile-preset")
      return BUNDLED_PROFILE_PRESET_SEEDS.map((seed) => ({
        id: seed.id,
        value: bundledPresetDocument(seed),
        revision: "1",
      }));
    if (cmd === "trusted_module_rpc" && args.method === "record.create") {
      const row = { ...args.payload, id: crypto.randomUUID(), revision: "1", created_at: "1" };
      profileRecords.push(row);
      return row;
    }
    if (cmd === "trusted_module_rpc" && args.method === "record.list")
      return profileRecords.filter((row) => row.collection === args.payload.collection);
    if (cmd === "project_query_entities") return { items: [person], total: 1, type_counts: [] };
    if (cmd === "project_list_documents") return [{ body: "Mira navigates the archipelago with a silver compass." }];
    return [];
  },
};
const failures = window.errors;
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const pane = document.createElement("div");
pane.className = "location-view";
pane.dataset.focused = "true";
document.body.append(pane);
const get = (s) => {
  const el = pane.querySelector(s);
  if (!el) throw Error("Missing " + s + " in " + pane.textContent.slice(0, 120));
  return el;
};
const box = (s) => get(s).getBoundingClientRect();
const check = (ok, message) => {
  if (!ok) failures.push(pane.style.width + " " + message);
};
const fits = (s) => {
  const el = get(s);
  check(
    el.clientWidth > 0 && el.scrollWidth <= el.clientWidth + 1 && box(s).right <= pane.clientWidth + 1,
    s + " width " + el.clientWidth + " content " + el.scrollWidth + " right " + box(s).right,
  );
};
async function test(component, props, run) {
  pane.style.width = "480px";
  const app = mount(component, { target: pane, props });
  flushSync();
  try {
    await wait(70);
    for (const width of [480, 610, 740]) {
      pane.style.width = width + "px";
      await run(width);
    }
  } catch (e) {
    failures.push(e.message);
  } finally {
    await unmount(app);
  }
}
async function profileOverview() {
  pane.style.width = innerWidth + "px";
  const score = (value) => ({ type: "number", value });
  const field = (name, value) => ({
    id: name,
    name,
    kind: "attribute",
    min: 0,
    max: 10,
    value: score(value),
    bands: { direction: "higher", low: 3, high: 8 },
  });
  const patch = (componentId, n) => ({ componentId, value: score(n) });
  const change = (id, year, reason, patches) => ({
    id,
    created_at: id,
    collection: "profile-change",
    revision: "1",
    value: { schemaVersion: 1, date: { year }, reason, patches },
  });
  profileRecords = [
    {
      id: "profile",
      collection: "profile",
      revision: "1",
      value: {
        schemaVersion: 1,
        components: [
          field("Agility", 7),
          field("Perception", 8),
          field("Presence", 3),
          field("Strength", 3),
          {
            id: "navigation",
            kind: "proficiency",
            name: "Navigation",
            scale: ["Novice", "Adept", "Expert"],
            value: { type: "rank", value: "Adept" },
          },
          {
            id: "gold",
            kind: "resource",
            name: "Gold",
            value: { type: "resource", current: 18, max: null, unit: "gp" },
          },
        ],
      },
    },
    change("1", 1156, "Injury", [patch("Agility", 4)]),
    change("2", 1158, "Apprenticeship", [patch("Agility", 9), patch("Presence", 5)]),
  ];
  const app = mount(ProfileEditor, {
    target: pane,
    props: { projectId: "fixture", entityId: person.id, entityType: person.type, entityName: person.name, open: true },
  });
  try {
    await wait(95);
    fits(".profile-card");
    fits(".highlights");
    fits(".measure");
    check(get('.measure[data-score="Agility"] small').textContent === "+2", "Wrong change from starting score");
    check(box(".track").width > 85, "Insufficient room for score bar");
    get('.measure[data-score="Agility"]').click();
    await wait(20);
    fits(".frame");
    fits(".profile-card ol");
    check(get(".profile-card ol").textContent.includes("4 → 9"), "Backdated injury missing from chart");
    check(pane.querySelectorAll(".plot path").length === 2, "Expected two steps");
  } finally {
    await unmount(app);
  }
}
async function profileSetup() {
  profileRecords = [];
  pane.style.width = innerWidth + "px";
  const app = mount(ProfileEditor, {
    target: pane,
    props: { projectId: "fixture", entityId: person.id, entityType: person.type, entityName: person.name, open: true },
  });
  try {
    await wait(80);
    const click = (label) => {
      const button = [...pane.querySelectorAll("button")].find((node) => node.textContent.trim() === label);
      if (!button) throw Error("Missing " + label);
      flushSync(() => button.click());
    };
    for (const selector of [".dialog", ".setup", ".setup aside", ".setup section", ".dialog-footer"]) fits(selector);
    check(box(".dialog-footer").bottom <= innerHeight, "Profile actions clipped");
    fits(".setup .preference");
    check(!pane.querySelector('.preset-card[aria-pressed="true"]'), "Person needs an explicit setting");
    flushSync(() =>
      [...pane.querySelectorAll(".preset-card")].find((b) => b.textContent.includes("D&D Character")).click(),
    );
    check(!get(".setup .preference").open, "default should be a separate action");
    get(".setup .preference summary").click();
    fits('[aria-label="Default preset for Person"]');
    check(box('[aria-label="Default preset for Person"]').height >= 30, "short preset menu");
    get(".setup .preference summary").click();
    check(box('[aria-label="Strength"]').width > 40, "Score too narrow");
    click("Start blank");
    click("Add field");
    const kind = get("form select");
    check(kind.offsetHeight === box("form input").height && kind.offsetHeight >= 32, "field type menu height");
    kind.value = "proficiency";
    kind.dispatchEvent(new Event("change", { bubbles: true }));
    await wait(20);
    fits(".setup form");
    const enter = (selector, value) => {
      const field = get(selector);
      field.value = value;
      field.dispatchEvent(new Event("input", { bubbles: true }));
    };
    enter("form input", "Navigation");
    enter("form label.wide input", "Novice, Adept, Expert");
    await wait(20);
    click("Add to Profile");
    await wait(20);
    fits('[aria-label="Navigation"]');
    check(document.activeElement === get('[aria-label="Navigation"]'), "Added rank lost focus");
    check(!get(".dialog-footer .primary-button").disabled, "Blank start cannot be saved");
    click("Create Profile");
    await wait(40);
    click("Record change");
    const year = get('[aria-label="Change date year"]');
    year.value = "1158";
    year.dispatchEvent(new Event("change", { bubbles: true }));
    await wait(15);
    click("Set values");
    const rank = get('[aria-label="Navigation"]');
    rank.value = "Expert";
    rank.dispatchEvent(new Event("change", { bubbles: true }));
    await wait(15);
    fits(".review");
    click("Save 1 change");
    await wait(40);
    fits("article");
    check(get("article").textContent.includes("Unset → Expert"), "Missing rank transition");
    click("Overview");
    await wait(10);
    fits(".profile-card");
    fits(".measure");
    get(".measure").click();
    await wait(20);
    fits(".frame");
    fits(".profile-card ol");
    check(get(".profile-card ol").textContent.includes("Unset → Expert"), "Rank chart text missing");
    check(document.activeElement === get(".profile-card .back"), "Focus lost on field inspection");
    click("Back to overview");
    await wait(10);
    check(document.activeElement === get(".measure"), "Focus lost returning to rank");
    click("Customize this Profile");
    fits(".definition");
    check(get('[aria-label="Rank 1"]').disabled, "Historical rank is editable");
    click("Back to Profile");
    await wait(10);
    click("Manage presets");
    await wait(30);
    click("Duplicate");
    fits(".definition");
    fits('[aria-label="Preset name"]');
  } finally {
    await unmount(app);
  }
}
function checkAppearance() {
  const root = document.documentElement;
  pane.style.width = "480px";
  pane.innerHTML = `<h2 style="font:var(--type-subject)">Mira Vale</h2>
    <div style="font:var(--type-row);min-height:var(--row-min-height)">Person</div>
    <a href="#mira" style="color:var(--link-ink)">Harbour Watch</a>
    <input class="control-field" aria-label="Occupation"><button class="primary-button">New person</button>`;
  const sample = () => {
    const css = (selector) => getComputedStyle(get(selector));
    return [
      css("h2").fontSize,
      css("div").fontSize,
      box("div").height,
      css("a").color,
      css("input").borderTopColor,
      css("button").backgroundColor,
      css("button").color,
    ];
  };
  const cases = [
    ["light", {}, "rgb(54, 83, 66)"],
    ["dark", {}, "rgb(171, 212, 174)"],
    ["light", { "accent-dark": "#624288", "on-accent": "#624288" }, "rgb(98, 66, 136)"],
  ];
  const expected = cases.map(([mode, overlay, color]) => {
    applyThemePreference(mode, root, false, overlay);
    const values = sample();
    check(values[0] === "28px" && values[1] === "14px" && values[2] >= 37, "entry type scale");
    check(values[3] === color && values[5] === color && values[6] !== color, "action pair in " + mode);
    check(values[4] !== getComputedStyle(get("input")).backgroundColor, "invisible field");
    return values;
  });
  cases.forEach(([resolved, overlay], i) => {
    const detail = { preference: resolved, resolved, tokens: resolveAppliedTokens(resolved, overlay) };
    if (i === 0) initializePluginTheme(detail);
    else {
      // Native appearance pushes replace the public tokens before notifying the webview.
      applyPluginAppearance(detail, root);
      window.dispatchEvent(new CustomEvent("daena:appearance", { detail }));
    }
    check(JSON.stringify(sample()) === JSON.stringify(expected[i]), "webview theme drift in " + resolved);
  });
  applyThemePreference("light", root, false);
  pane.replaceChildren();
}
async function readArticle() {
  const labels = Array.from({ length: 16 }, (_, i) => "Column " + (i + 1));
  const markdown = [
    "Meet [[]](m), [[]](old) and [the lighthouse](daena://entity/lost).",
    "",
    "| " + labels.join(" | ") + " |",
    "| " + labels.map(() => "---").join(" | ") + " |",
    "| " + labels.map(() => "Tide").join(" | ") + " |",
    "",
    "A".repeat(250),
  ].join("\n");
  const entities = [person, { id: "old", name: "Old Quay", deleted: true }];
  let activated;
  await test(MarkdownArticle, { markdown, entities, onOpenEntity: (id) => (activated = id) }, async (width) => {
    const body = get(".markdown-body");
    const article = get(".markdown-article");
    const css = getComputedStyle(body);
    check(css.fontFamily.includes("Georgia") && css.fontSize === "19px", "reading font");
    check(Math.abs(parseFloat(css.lineHeight) - 31.16) < 0.1, "reading line height");
    check(getComputedStyle(article).paddingTop === "32px", "article spacing");
    const active = get('[data-entity-id="m"]');
    check(
      active.textContent.trim() === person.name && getComputedStyle(active).textDecorationLine === "underline",
      "live link",
    );
    const archived = get(".entity-reference-archived");
    const missing = get(".entity-reference-missing");
    check(archived.textContent.trim() === "Old Quay" && archived.ariaLabel.includes("Archived"), "archived name");
    check(missing.textContent.trim() === "the lighthouse" && missing.ariaLabel.includes("Missing"), "custom label");
    check(
      getComputedStyle(archived).textDecorationStyle !== getComputedStyle(missing).textDecorationStyle,
      "link states",
    );
    active.click();
    check(activated === person.id, "article opens the named entry");
    const scroll = get(".table-scroll");
    check(scroll.scrollWidth > scroll.clientWidth && scroll.tabIndex === 0, "wide table can scroll with the keyboard");
    scroll.scrollLeft = 40;
    check(scroll.scrollLeft > 0, "table scrolls locally");
    fits(".markdown-body");
    if (width === 740) {
      pane.style.width = "1100px";
      const measure = document.createElement("div");
      measure.style.width = "63ch";
      body.append(measure);
      check(Math.abs(body.clientWidth - measure.clientWidth) <= 1, "reading measure");
      check(
        Math.abs(2 * box(".markdown-body").left + body.clientWidth - pane.clientWidth) < 2,
        "centred reading column",
      );
    }
  });
}

async function quickOpen() {
  pane.style.width = "610px";
  const source = document.createElement("button");
  const destination = document.createElement("button");
  pane.append(source, destination);
  source.focus();
  const items = Array.from({ length: 20 }, (_, i) => ({
    id: String(i),
    category: "Results",
    label: i === 19 ? "海".repeat(70) : "Entry " + i,
    description: "Person",
    action: { kind: "entity", entityId: String(i) },
  }));
  const opened = [];
  let closed = false;
  const props = {
    items,
    query: "",
    isMac: true,
    loading: false,
    onQueryChange: () => {},
    onClose: () => (closed = true),
    onSelect: (item, intent) => opened.push([item.id, intent]),
  };
  const app = mount(QuickOpen, { target: pane, props });
  await tick();
  await tick();
  const input = get("#quick-open-query");
  const key = async (key, options = {}) => {
    input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options }));
    await tick();
  };
  const selected = (index) => {
    const row = get('.quick-open-item[aria-selected="true"]');
    const bounds = box(".quick-open-results");
    const rect = row.getBoundingClientRect();
    check(
      row.id === "quick-open-item-" + index && input.getAttribute("aria-activedescendant") === row.id,
      "active result",
    );
    check(rect.top >= bounds.top && rect.bottom <= bounds.bottom, "active result scrolled out of view");
    check(rect.right <= box(".open-side").left, "side action overlaps label");
  };
  try {
    check(document.activeElement === input, "Quick Open search focus");
    await key("End");
    selected(19);
    await key("ArrowDown");
    selected(0);
    await key("ArrowUp");
    selected(19);
    await key("Enter", { isComposing: true });
    await key("Enter", { metaKey: true });
    await key("Home");
    selected(0);
    await key("Enter", { altKey: true });
    check(JSON.stringify(opened) === '[["19","new-tab"],["0","side"]]', "Quick Open keyboard intents");
    await key("Escape");
    check(closed, "Escape dismisses Quick Open");
  } finally {
    // Routing runs as soon as the overlay is gone. A delayed focus would switch back to the source.
    const removal = unmount(app);
    check(document.activeElement === source, "Quick Open restores its opener");
    destination.focus();
    await removal;
    await tick();
    check(document.activeElement === destination, "Quick Open stole focus from the other group");
    pane.replaceChildren();
  }
}

async function templateGallery() {
  pane.style.width = "692px";
  const groups = [
    ["Lore", ["Person", "Place", "Object", "Culture", "Species", "Religion"]],
    ["Houses", ["House"]],
    ["Timeline", ["Event", "Period", "Date", "Calendar"]],
    ["Writing", ["Manuscript", "Reference"]],
    ["Language", ["Language"]],
  ].map(([label, templates]) => ({
    id: label,
    label,
    options: templates.map((key) => ({
      key,
      label: key,
      description: "About " + key,
      icon: { kind: "catalog", id: "unknown" },
    })),
  }));
  const choices = [];
  const app = mount(TemplateGallery, { target: pane, props: { groups, onChoose: (key) => choices.push(key) } });
  await tick();
  const search = get(".template-search input");
  const key = async (key, options = {}) => {
    document.activeElement.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...options }),
    );
    await tick();
  };
  const filter = async (value) => {
    search.focus();
    search.value = value;
    search.dispatchEvent(new Event("input", { bubbles: true }));
    await tick();
  };
  try {
    check(document.activeElement === search, "New focuses search");
    check(box('[data-template-key="House"]').left < box('[data-template-key="Event"]').left, "template column order");
    await key("ArrowDown");
    await key("ArrowRight");
    for (let i = 0; i < 3; i++) await key("ArrowDown");
    check(document.activeElement.dataset.templateKey === "Calendar", "calendar reachable across groups");
    check(get(".template-hint").textContent === "About Calendar", "focused template help");
    await filter("ＷＲＩＴＩＮＧ manu");
    await key("Enter", { isComposing: true });
    await key("Enter");
    await filter("absent");
    await key("Enter");
    check(choices.join() === "Manuscript" && !!get('[role="status"]'), "composition and empty queries never choose");
    get(".template-search button").click();
    await tick();
    check(
      document.activeElement === search && pane.querySelectorAll("[data-template-key]").length === 14,
      "clear search",
    );
  } finally {
    await unmount(app);
  }
}

async function projectHome() {
  const icon = { kind: "catalog", id: "person" };
  const shortcut = {
    icon,
    key: "person",
    group: "Lore",
    name: "Person",
    label: "New person",
    description: "Describe a character.",
  };
  const creation = { templates: [shortcut], shortcuts: [shortcut], hasTemplates: true, canLinkPerson: true };
  for (const count of [0, 1, 2, 7]) {
    const recents = Array.from({ length: Math.min(6, count) }, (_, i) => ({
      entity: { ...person, id: String(i), name: i === 0 ? "Mira".repeat(25) : "Person " + i },
      icon,
      typeLabel: "Person",
      updatedLabel: "Dec 22, 2026",
      openLabel: "Open person",
      available: true,
    }));
    const actions = [];
    await test(
      ProjectHome,
      {
        root: "/fixture/home",
        projectName: "Eldermere",
        activeEntityCount: count,
        snapshotChangeCount: 0,
        creation,
        recents,
        isMac: true,
        workspaces: [{ section: "lore", title: "Lore", description: "People and places", count }],
        onCreate: (key) => actions.push(key),
        onNewEntry: () => actions.push("gallery"),
        onOpenEntity: (entity, intent) => actions.push(entity.id + ":" + intent),
      },
      async () => {
        fits(".project-home");
        fits(".shortcut");
        check(!!pane.querySelector(".continue") === !!count, "only continue an existing entry");
        check(!!pane.querySelector(".start p") === !!count, "hide the character tip on empty Home");
        check(!!pane.querySelector(".edits") === count > 1, "no empty recent edits section");
        check(pane.querySelectorAll(".recent").length === Math.max(0, recents.length - 1), "deduplicated recent edits");
        check(!get(".counts").innerText.includes("0"), "no zero totals");
        actions.length = 0;
        get(".shortcut").click();
        get(".shortcut:last-child").click();
        check(actions.join() === "person,gallery", "direct and gallery creation paths");
        if (count) {
          fits(".identity");
          get(".featured .text-action").click();
          get(".featured .primary-button").click();
          check(actions.slice(-2).join() === "0:side,0:current", "latest entry and split actions");
        }
        if (count > 1) {
          get(".recent").dispatchEvent(new MouseEvent("click", { bubbles: true, metaKey: true }));
          check(actions.at(-1) === "1:new-tab", "modifier opens recent edit in a tab");
        }
        const toggle = get("footer button");
        toggle.click();
        await tick();
        fits(".project-home .workspace");
        toggle.click();
        await tick();
        check(toggle.getAttribute("aria-expanded") === "false", "workspace directory closes");
        if (count !== 7) return;

        get(".customize").click();
        await tick();
        fits(".home-editor");
        fits(".preview");
        check(box(".preview").top >= box(".home-editor").bottom - 1, "editor stacks above preview");
        const toggleSection = async (label) => {
          get(`[role="switch"][aria-label="${label}"]`).click();
          await tick();
        };
        await toggleSection("Continue working");
        check(pane.querySelectorAll(".recent").length === 6, "recent list absorbs the latest entry");
        await toggleSection("Show recent activity");
        check(!pane.querySelector(".recent,.continue"), "master hides both sections");
        await toggleSection("Show recent activity");
        check(!pane.querySelector(".continue") && pane.querySelectorAll(".recent").length === 6, "switches restored");
        const arrow = get('[aria-label="Move Continue working down"]');
        arrow.click();
        await tick();
        check(document.activeElement === arrow, "focus follows a moved row");
        get(".home-editor footer .quiet-button").click();
        await tick();
        check(
          !!pane.querySelector(".continue") && document.activeElement === get(".customize"),
          "cancel restores Home",
        );
      },
    );
  }
}

async function compareCollections() {
  const cases = [
    ["Lore library", ["Library", "Wiki", "Graph"], "entry", true],
    ["Houses", ["Houses", "Tree"], "house"],
    ["Timeline", ["Events", "Calendars", "Timeline"], "event", true],
    ["Timeline", ["Events", "Calendars", "Timeline"], "calendar", true],
    ["Writing Studio", ["Manuscripts", "Reference"], "manuscript"],
    ["Writing Studio", ["Manuscripts", "Reference"], "reference page"],
    ["Languages", [], "language"],
    ["Maps", [], "map"],
  ];
  for (const mode of ["dark", "light"]) {
    applyThemePreference(mode, document.documentElement, false);
    for (const [title, tabs, entry, guide] of cases) {
      const near = (value, target, label) =>
        check(Math.abs(value - target) <= 1, `${mode} ${entry} ${label} at ${value}, expected ${target}`);
      for (const populated of [false, true]) {
        pane.style.width = "932px";
        const app = mount(CollectionFixture, { target: pane, props: { title, tabs, entry, guide, populated } });
        try {
          flushSync();
          const header = box(".workspace-heading");
          near(header.height, 58, "header");
          if (populated) {
            const search = get("input");
            near(box("input").top - header.top, 121, "search in a 245px list");
            flushSync(() => get(".toggle").click());
            check(!search.getClientRects().length && !box(".collection-panel").width, "hidden list takes no space");
            flushSync(() => get(".toggle").click());
            check(search === get("input") && search.offsetWidth, "restoring a hidden list keeps its controls");
          } else {
            const start = ".workspace-start h2";
            near(box(start).left - header.left, 176, "heading left");
            near(box(start).top - header.top, 143, "heading top");
            if (title !== "Maps") near(box(".workspace-start .primary-button").height, 36, "action height");
            for (const width of [1181, 1180, 761, 760, 480]) {
              pane.style.width = width + "px";
              fits(start);
              fits(".workspace-start button");
              near(box(start).left - header.left, Math.max((width - 580) / 2, width <= 760 ? 20 : 40), "inset");
            }
          }
        } finally {
          await unmount(app);
        }
      }
    }
  }
}

async function crowdedTimeline() {
  const target = document.createElement("div");
  pane.append(target);
  const destroy = mountTimeline(target, {
    module: {
      id: "daena.timeline",
      schemas: [{ entityTypes: [{ id: "daena.timeline:event", name: "Event" }], fields: [] }],
    },
    mapsNavigationEnabled: async () => false,
    listEntities: async () =>
      Array.from({ length: 40 }, (_, i) => ({
        id: String(i),
        type: "daena.timeline:event",
        name: i === 39 ? "Departure" : "Arrival " + i,
      })),
    listOwnFields: async (id) => ({ startsAt: id === "0" ? "2025-01-01" : id === "1" ? "2025-06-02" : "2025-02-06" }),
    listEnabledManifests: async () => [],
    listSharedFields: async () => [],
    listRelationships: async () => [],
  });
  try {
    const cluster = () => target.querySelector(".vis-cluster");
    for (const query of [null, "Arrival", ""]) {
      if (query !== null) {
        const search = get(".timeline-search");
        search.value = query;
        search.dispatchEvent(new Event("input"));
      }
      await wait(450);
      for (let i = 0; !query && !cluster() && i < 20; i++) await wait(50);
      check(Boolean(cluster()) === !query, "cluster count at " + (query ? 39 : 40) + " events");
      check(target.querySelectorAll(".timeline-event-card").length === (query ? 39 : 40), "lost events in outline");
    }
  } finally {
    destroy();
    target.remove();
  }
}

async function shortSpans() {
  const target = document.createElement("div");
  pane.append(target);
  const dates = [
    ["0001-01-01"],
    ["0021-11-19"],
    ["0038-09-04", "0042-03-14"],
    ["0042-03-15", "0042-06-02"],
    ["0067-07-22", "0068-02-11"],
    ["0071-04-08", "0071-04-10"],
  ];
  const type = "daena.timeline:event";
  const destroy = mountTimeline(target, {
    module: { id: "daena.timeline", schemas: [{ entityTypes: [{ id: type, name: "Event" }], fields: [] }] },
    listEntities: async () =>
      dates.map((_, i) => ({ id: String(i), type, name: i === 5 ? "Opening of the Sunken Archive" : "Event " + i })),
    listOwnFields: async (id) => ({ startsAt: dates[id][0], endsAt: dates[id][1] }),
    listEnabledManifests: async () => [],
    listSharedFields: async () => [],
    listRelationships: async () => [],
    mapsNavigationEnabled: async () => false,
  });
  try {
    await wait(500);
    for (let n = 0; n < 40 && target.querySelector(".vis-loading-screen")?.clientWidth; n++) await wait(50);
    const captions = [...target.querySelectorAll(".vis-item .vis-item-content")];
    check(captions.length === 6, "missing fitted captions");
    const bounds = box(".timeline-canvas");
    for (const caption of captions) {
      const rect = caption.getBoundingClientRect();
      check(rect.right <= bounds.right && rect.height >= 35, "clipped or small date caption");
      const hit = document.elementFromPoint(rect.right - 6, rect.top + 12);
      check(caption.contains(hit), "clipped date label " + JSON.stringify([rect, hit?.className]));
    }
    get('[aria-label="Show outline"]').click();
    get('[data-event-id="3"]').click();
    get('[aria-label="Show chart"]').click();
    await wait(300);
    check(get(".vis-selected").textContent.includes("Event 3"), "outline switch lost selection");
    check(get(".timeline-filters-button").getAttribute("aria-expanded") === "false", "filters opened on resize");
  } finally {
    destroy();
    target.remove();
  }
}

async function calendarRuler() {
  const target = document.createElement("div");
  pane.append(target);
  const events = ["2025-01-01", "2025-02-06", "2025-05-18"];
  const destroy = mountTimeline(target, {
    module: {
      id: "daena.timeline",
      schemas: [{ entityTypes: [{ id: "daena.timeline:event", name: "Event" }], fields: [] }],
    },
    mapsNavigationEnabled: async () => false,
    listEntities: async () => [
      ...events.map((_, i) => ({ id: String(i), type: "daena.timeline:event", name: "Tide " + i })),
      { id: "tides", type: "daena.timeline:calendar", name: "Tides" },
    ],
    listCalendarDefinition: async () =>
      applyYearPreset("ten-36", { ...emptyCalendarDefinition(), startingYear: 1, epoch: { year: 2025 } }),
    listOwnFields: async (id) => ({ startsAt: events[id] }),
    listEnabledManifests: async () => [],
    listSharedFields: async () => [],
    listRelationships: async () => [],
  });
  try {
    await wait(500);
    const chart = get(".vis-timeline");
    const calendar = get(".timeline-calendar");
    calendar.value = "tides";
    calendar.dispatchEvent(new Event("change"));
    const boundary = '.calendar-ruler [data-time="' + Date.UTC(2025, 1, 6) + '"]';
    const compare = () => {
      const point = [...target.querySelectorAll(".vis-point")].find((el) => el.textContent.includes("Tide 1"));
      const dot = point.querySelector(".vis-dot").getBoundingClientRect();
      const drift = Math.abs(dot.left + dot.width / 2 - box(boundary).left);
      check(drift <= 2, "custom month boundary drifted " + drift);
      check(chart === get(".vis-timeline"), "filter rebuilt the chart");
    };
    await wait(400);
    compare();
    const prior = box(boundary).left;
    const search = get(".timeline-search");
    search.value = "Tide 1";
    search.dispatchEvent(new Event("input"));
    await wait(450);
    compare();
    check(Math.abs(box(boundary).left - prior) <= 2, "search moved the visible interval");
    get('[aria-label="Zoom in"]').click();
    await wait(650);
    compare();
  } finally {
    destroy();
    target.remove();
  }
}

async function checkRecentProjectDialog() {
  pane.replaceChildren();
  const app = mount(DialogHost, { target: pane });
  for (const [mode, language] of [
    ["dark", "ja"],
    ["light", "en"],
  ]) {
    applyThemePreference(mode, document.documentElement, false);
    setDisplayLanguage(language);
    for (const [index, action] of [
      [0, null],
      [1, "remove"],
      [2, "locate"],
      [-1, null],
    ]) {
      const response = recentProjectDialog("Project folder not found", "Atlas\n/" + "long-folder".repeat(20));
      await tick();
      const dialog = get("dialog[open]");
      const buttons = dialog.querySelectorAll("button");
      check(document.activeElement === buttons[0], "recent dialog must focus Cancel");
      check(buttons[2].textContent === (language === "ja" ? "プロジェクトを探す" : "Locate project"), "Locate label");
      check(dialog.scrollWidth <= dialog.clientWidth + 1, "long project path overflowed");
      if (index === -1) dialog.dispatchEvent(new Event("cancel", { cancelable: true }));
      else buttons[index].click();
      check((await response) === action, "recent dialog resolved the wrong action");
      await tick();
      check(!pane.querySelector("dialog[open]"), "recent dialog did not close");
    }
  }
  await unmount(app);
}

async function checkExtensionDiscovery() {
  pane.replaceChildren();
  let requests = 0;
  const day = 24 * 60 * 60 * 1000;
  const now = Date.now();
  const saved = Math.floor(now / 1000);
  const click = (selector) => flushSync(() => get(selector).click());
  const discover = ".sections button:nth-child(2)";
  const toggle = ".catalog [role=switch]";
  const browse = ".catalog .row button";
  const show = (overrides = {}) => {
    const app = mount(ExtensionsPanel, {
      target: pane,
      props: {
        adminPlugins: [],
        missingPlugins: [],
        adminBusy: false,
        installing: null,
        pluginActionId: null,
        registryCatalog: [],
        registryBusy: false,
        registryError: "",
        catalogSource: "none",
        catalogSavedAt: null,
        actions: {
          rememberTrigger() {},
          catalogRefresh: new CatalogRefresh(),
          async refreshPluginRegistry() {
            requests++;
          },
        },
        ...overrides,
      },
    });
    flushSync();
    return app;
  };
  let app = show();
  click(discover);
  check(requests === 0 && get(toggle).getAttribute("aria-checked") === "false", "Discover must start offline");
  check(
    get(browse).textContent.includes("Browse extensions") && get(".connection").textContent.includes("GitHub"),
    "missing first visit disclosure",
  );
  const drawing = get(".intro img");
  check(drawing.getAttribute("src") === "/illustrations/notebook-compass.svg", "wrong illustration path");
  // The standalone WebKit fixture has no static file server.
  drawing.src = notebook;
  await drawing.decode();
  for (const [mode, width] of [
    ["dark", 290],
    ["light", 820],
  ]) {
    pane.style.width = width + "px";
    applyThemePreference(mode, document.documentElement, false);
    [".extensions", ".catalog", ".connection", toggle, browse].forEach(fits);
    check((getComputedStyle(drawing).filter !== "none") === (mode === "dark"), "notebook contrast in " + mode);
  }
  click(browse);
  check(requests === 1 && !new CatalogRefresh().enabled, "manual browsing changed opt-in");
  await unmount(app);

  app = show({ catalogSource: "saved", catalogSavedAt: saved });
  click(discover);
  click(toggle);
  check(new CatalogRefresh().enabled && requests === 1, "preference not saved or fresh cache ignored");
  check(!pane.querySelector(".intro") && pane.textContent.includes("No community extensions"), "empty saved catalog");
  await unmount(app);

  app = show({ catalogSource: "saved", catalogSavedAt: saved - 86401 });
  click(".sections button:nth-child(3)");
  check(requests === 1, "opening Installed or Updates fetched the catalog");
  click(discover);
  check(requests === 2, "stale catalog did not refresh on Discover");
  await unmount(app);

  app = show({ registryError: "Offline" });
  click(discover);
  check(requests === 2 && get(browse).textContent.includes("Try again"), "unexpected automatic retry");
  click(browse);
  check(requests === 3 && !get("header button").disabled, "retry or offline install unavailable");
  click(toggle);
  check(!new CatalogRefresh().enabled, "opt-out did not persist");
  await unmount(app);

  const entry = { id: "notes", name: "Field notes", version: "1.0", publisher: "Atlas", artifactUrl: "" };
  app = show({ catalogSource: "saved", registryCatalog: [entry], registryError: "Offline", catalogSavedAt: saved });
  click(discover);
  check(
    get("article").textContent.includes(entry.name) && get(".warning").textContent.includes("saved results"),
    "offline failure hid saved entries",
  );
  await unmount(app);
  app = show({ registryBusy: true });
  click(discover);
  check(get(browse).disabled && get(browse).textContent.includes("Loading"), "loading action still enabled");
  await unmount(app);

  const policy = new CatalogRefresh();
  check(!policy.beginIfDue(null, now + 2 * day), "disabled refresh made a request");
  policy.setEnabled(true);
  check(!policy.beginIfDue(null, now + day - 1), "failed attempt ignored before 24 hours");
  check(policy.beginIfDue(null, now + day + 60000), "automatic retry blocked after 24 hours");
  policy.setEnabled(false);
}

async function checkExtensionActions() {
  const entry = {
    id: "notes",
    name: "Notes",
    version: "1.0",
    publisher: "Atlas",
    artifactUrl: "",
    digest: "a".repeat(64),
    releaseNotes: "Catalog changes",
  };
  const plugin = {
    ...entry,
    distribution: { origin: "installed" },
    enabled: false,
    dependencyState: { resolved: true, order: [] },
    lifecycle: { state: "disabled" },
    installedVersions: [{ version: entry.version, publisher: entry.publisher, digest: entry.digest }],
  };
  const second = { ...plugin, id: "maps", name: "Atlas".repeat(20) };
  const local = { ...plugin, id: "file-only", name: "Local notes" };
  const failure = writable("");
  const adminError = fromStore(failure);
  const plugins = writable([second]);
  const current = fromStore(plugins);
  const notice = writable(null);
  const feedback = fromStore(notice);
  const progress = writable(null);
  const installing = fromStore(progress);
  let trigger, dialog, requested, upgrade;
  const review = (item) => {
    requested = item.id;
    dialog = mount(ExtensionDialog, {
      target: pane,
      props: {
        trigger,
        title: item.name,
        intro: item.version,
        children: createRawSnippet(() => ({ render: () => "<p>Review</p>" })),
        cancel: () => unmount(dialog),
      },
    });
  };
  const panel = mount(ExtensionsPanel, {
    target: pane,
    props: {
      get adminPlugins() {
        return current.current;
      },
      get adminError() {
        return adminError.current;
      },
      get extensionNotice() {
        return feedback.current;
      },
      get installing() {
        return installing.current;
      },
      missingPlugins: [],
      registryCatalog: [entry, second],
      catalogSource: "saved",
      actions: {
        catalogRefresh: new CatalogRefresh(),
        rememberTrigger: (button) => (trigger = button),
        installFromCatalog: review,
        installFromPicker: () => review(local),
        retryAdmin: () => {
          plugins.set([plugin, local]);
          failure.set("");
        },
        togglePluginEnabled: review,
        previewUpgrade: (item, version) => (upgrade = [item.id, version]),
      },
    },
  });
  const click = (selector) => flushSync(() => get(selector).click());
  const card = 'article[aria-label="Notes"] [data-extension-action]';
  const button = card + " button";
  const shortcut = '[role="status"] .note button';
  flushSync();
  click(".sections button:nth-child(2)");
  check(get(button).textContent.includes("Review"), "missing package review");
  click(button);
  progress.set(entry);
  await tick();
  check(get(card).textContent.includes("Installing") && !pane.querySelector(button), "duplicate install available");
  check(get('article[aria-label^="Atlas"] button').disabled, "other action enabled during installation");
  plugins.set([second, plugin]);
  progress.set(null);
  notice.set({ message: "Installed Notes", installed: entry });
  await unmount(dialog);
  await tick();
  check(document.activeElement === get(button), "installation lost focus on Discover");
  check(get(button).textContent.includes("Enable in this project"), "missing project action");
  check(get(shortcut).textContent === get(button).textContent, "install notice did not offer the same action");
  check(pane.querySelectorAll("article [data-extension-action] button").length === 2, "lost previous install");
  click(button);
  check(requested === entry.id && document.activeElement === get("dialog footer button"), "wrong permission review");
  click("dialog footer button");
  await tick();
  check(document.activeElement === get(button), "cancelling permission review lost the action");
  pane.style.width = "290px";
  applyThemePreference("dark", document.documentElement, false);
  setDisplayLanguage("ja");
  await tick();
  check(get(button).textContent.includes("このプロジェクトで有効にする"), "untranslated project action");
  [".extensions", ".note", card, button, 'article[aria-label^="Atlas"]'].forEach(fits);
  setDisplayLanguage("en");
  applyThemePreference("light", document.documentElement, false);
  pane.style.width = "820px";
  click(button);
  notice.set({ message: "Enabled Notes" });
  plugins.set([second, { ...plugin, enabled: true }]);
  await unmount(dialog);
  await tick();
  check(
    document.activeElement === get(card) && get(card).textContent.includes("Enabled in this project"),
    "lost enabled status",
  );
  check(!pane.querySelector(button) && !pane.querySelector(shortcut), "enable action could disable the extension");
  const candidate = { ...plugin.installedVersions[0], isActiveCandidate: true };
  const previous = { version: "0.9", isSelected: true };
  const upgradeable = {
    ...plugin,
    enabled: true,
    selectedVersion: previous.version,
    installedVersions: [previous, candidate],
  };
  plugins.set([second, upgradeable]);
  await tick();
  click(button);
  check(upgrade?.join("/") === "notes/1.0", "wrong Discover upgrade target");
  const differentBuild = { ...candidate, digest: "b".repeat(64) };
  plugins.set([{ ...upgradeable, installedVersions: [previous, differentBuild] }]);
  await tick();
  check(!pane.querySelector(button) && get(card).textContent.includes("Installed"), "offered a mismatched update");
  click(".sections button:nth-child(3)");
  check(!get(".notes").textContent.includes(entry.releaseNotes), "local update inherited catalog notes");
  click(".sections button:nth-child(2)");
  plugins.set([{ ...plugin, installedVersions: [differentBuild] }]);
  notice.set({ message: "Installed Notes", installed: entry });
  await tick();
  check(!pane.querySelector(button) && !pane.querySelector(shortcut), "offered to enable a different package");

  plugins.set(null);
  notice.set(null);
  failure.set("Could not refresh");
  await tick();
  check(!pane.querySelector(button) && get(shortcut).textContent.includes("Retry loading"), "stale project action");
  click("header button");
  click("dialog footer button");
  await tick();
  check(get(shortcut).textContent.includes("Retry loading"), "cancelling a file review lost retry");
  notice.set({ message: "Installed Local notes from file", installed: local });
  await tick();
  check(get(shortcut).textContent.includes("Retry loading"), "install notice hid retry");
  get(shortcut).focus();
  click(shortcut);
  await tick();
  await tick();
  check(get(button).textContent.includes("Enable in this project"), "retry did not restore the current project");
  check(
    document.activeElement === get(shortcut) && get(shortcut).textContent.includes("Enable"),
    "retry lost the file shortcut",
  );
  click(shortcut);
  check(requested === local.id && trigger === get(shortcut), "file installation shortcut lost the reviewed extension");
  await unmount(dialog);
  await unmount(panel);
}

async function checkTreeLink() {
  const records = [person, { ...person, id: "b", name: "Other candidate" }];
  const links = [];
  const page = (items) => ({ items, total: items.length, offset: 0, limit: 20, hasMore: false });
  const treeContext = {
    modules: { list: async () => [] },
    fields: { listShared: async () => [] },
    entities: {
      query: async ({ types }) => page(records.filter((record) => types.includes(record.type))),
      getMany: async (ids) => records.filter((record) => ids.includes(record.id)),
      create: async (input) => {
        const child = { ...input, id: "child", revision: "1" };
        records.push(child);
        return child;
      },
    },
    relationships: {
      query: async ({ entityIds, relationshipTypes, direction }) =>
        page(
          links.filter(
            (link) =>
              relationshipTypes.includes(link.type) &&
              ((direction !== "incoming" && entityIds.includes(link.sourceId)) ||
                (direction !== "outgoing" && entityIds.includes(link.targetId))),
          ),
        ),
      create: async (input) => {
        const link = { ...input, id: "parent-link", revision: "1" };
        links.push(link);
        return link;
      },
    },
  };
  const app = mount(Fixture, { target: pane, props: { surface: "tree", person, treeContext } });
  const click = (label) => {
    const button = [...pane.querySelectorAll("button")].find((b) => b.textContent.trim() === label);
    if (!button) throw Error("Missing Tree action " + label + ": " + pane.textContent.slice(-400));
    flushSync(() => button.click());
  };
  await wait(250);
  click("Add child");
  click("Create person");
  const name = get('[role="dialog"] label input');
  name.value = "New child";
  flushSync(() => name.dispatchEvent(new Event("input", { bubbles: true })));
  click("Create and link");
  await wait(300);
  check(!pane.querySelector('[role="dialog"]'), "successful link blocked the tree");
  check(get(".connections").textContent.includes("New child"), "new child missing from connections");
  check(get(".family-status").textContent.includes("Open in Lore"), "lost Lore action");
  click("Add child");
  await wait(350);
  const candidates = get('[role="dialog"]').textContent;
  check(
    candidates.includes("Other candidate") && !candidates.includes("New child"),
    "stale child candidates " + candidates,
  );
  await unmount(app);
}

async function checkCalendarEditor() {
  pane.replaceChildren();
  const editor = mount(CalendarEditor, {
    target: pane,
    props: {
      entityId: "calendar",
      context: { records: { list: async () => [] }, relationships: { list: async () => [] } },
      askLeave: async () => null,
    },
  });
  await wait(40);
  get(".calendar-summary-head button").click();
  await tick();
  const presets = [...pane.querySelectorAll(".calendar-presets button")];
  presets.find((el) => el.textContent.includes("12 × 30")).click();
  await tick();
  const months = [...pane.querySelectorAll(".months li")];
  check(months.length === 12, "calendar preset lost months");
  const columns = new Set(months.map((row) => row.getBoundingClientRect().left)).size;
  check(columns === (innerWidth >= 802 ? 2 : 1), "unexpected calendar column count " + columns);
  check(
    months.every((row) => row.scrollWidth <= row.clientWidth + 1),
    "calendar month controls overflow",
  );
  const first = get(".months input");
  first.value = "A very long month name in the middle of winter";
  first.dispatchEvent(new Event("input", { bubbles: true }));
  first.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  get(".calendar-backdrop").click();
  await tick();
  check(get(".months input").value === first.value, "calendar lost the edited month");
  await unmount(editor);
}

async function run() {
  checkAppearance();
  await checkRecentProjectDialog();
  await checkExtensionDiscovery();
  await checkExtensionActions();
  await compareCollections();
  await readArticle();
  await quickOpen();
  await templateGallery();
  await projectHome();
  await checkCalendarEditor();
  // WebKit can ignore min-height on a native select even when the CSS matches.
  pane.style.width = "240px";
  pane.innerHTML = `<select class="control-field"><option>Current version</option></select>
    <label style="display:flex;gap:8px"><input type="checkbox" class="choice-input">
      Back up after each snapshot, including attachments</label>`;
  check(box("select").height >= 36, "short native select");
  check(box("select").width === pane.clientWidth, "select width");
  check(box("input").width === 16 && box("input").height === 16, "distorted checkbox");
  pane.replaceChildren();
  await profileSetup();
  await profileOverview();
  pane.style.display = "flex";
  pane.style.flexDirection = "column";
  for (const [reference, template, canLinkPerson] of [
    [false, "manuscript", true],
    [false, "Story".repeat(22), false],
    [true, "reference page", true],
    [false, null, true],
  ]) {
    let action = "";
    await test(
      WritingStart,
      {
        reference,
        template,
        canLinkPerson,
        onCreate: () => (action = "create"),
        onExtensions: () => (action = "extensions"),
      },
      () => {
        fits(".workspace-start h2");
        fits(".workspace-start button");
        check(pane.querySelectorAll("button").length === 1, "empty writing offers one action");
        check(!!pane.querySelector("kbd") === (!!template && !reference && canLinkPerson), "inapplicable Lore tip");
        get("button").click();
        check(action === (template ? "create" : "extensions"), "empty writing action");
      },
    );
  }
  for (const menu of [false, true]) {
    for (const unavailable of ["", "The Maps plugin view is not available"]) {
      const chosen = [];
      await test(MapCreationOptions, { menu, unavailable, onChoose: (value) => chosen.push(value) }, async () => {
        const buttons = pane.querySelectorAll("[data-map-create]");
        check(buttons.length === 2, "both map providers offered");
        chosen.length = 0;
        for (const button of buttons) {
          fits(`[data-map-create="${button.dataset.mapCreate}"]`);
          const help = document.getElementById(button.getAttribute("aria-describedby").split(" ")[0]);
          if (!menu) {
            const inset =
              button.querySelector("svg").getBoundingClientRect().left - button.getBoundingClientRect().left;
            check(inset >= 8, "map option icon touches hover edge");
          }
          if (menu) {
            button.parentElement.querySelector(".map-help").focus();
            await tick();
          }
          check(help.getBoundingClientRect().height > 0, "map option description");
          if (menu) check(help.getBoundingClientRect().top >= box('[role="menu"]').bottom, "map help covers choices");
          check(button.disabled === !!unavailable, "map availability");
          button.click();
        }
        check(chosen.join() === (unavailable ? "" : "canvas,physical"), "map provider dispatch");
        if (unavailable) check(get('[role="status"]').innerText === unavailable, "missing map provider reason");
      });
    }
  }
  await test(SandboxView, { pluginId: "daena.writing", instanceId: "writing", title: "Manuscript" }, async (width) => {
    const child = get(".sandbox-view-container");
    const menu = new DOMRect(210, 0, 150, width === 480 ? 240 : 68);
    for (const menus of [[menu], [menu], []]) {
      const bottom = menus[0]?.bottom ?? 0;
      check(reserveMenuSpace(child, menus), "menu hid the webview");
      await wait(110);
      check(
        nativeVisible &&
          nativeBounds.y === bottom &&
          nativeBounds.height === pane.clientHeight - bottom &&
          nativeBounds.width === width,
        "native editor bounds " + JSON.stringify(nativeBounds),
      );
    }
  });
  pane.style.display = "";
  const fields = {
    typeLabel: "Person",
    entityName: person.name,
    chips: [
      { id: "relationships", label: "Relationships", count: 2 },
      { id: "profile", label: "Profile" },
      { id: "assets", label: "Assets", count: 0 },
    ],
  };
  let opened;
  await test(InspectorOverview, { ...fields, onOpenTab: (id) => (opened = id) }, async () => {
    check(get(".inspector-heading h2").textContent === "Details", "pane name differs from toggle");
    check(get(".entity-name").textContent.includes(person.name), "missing subject in Details");
    const chips = [...pane.querySelectorAll(".chip")];
    check(chips.length === 3 && get(".chip em").textContent === "2", "lost field shortcut or count");
    check(pane.querySelectorAll(".chip em").length === 1, "empty field count");
    chips[2].click();
    check(opened === "assets" && document.activeElement === chips[2], "empty field shortcut lost focus");
  });
  await test(Editor, { value: "An entry.", embedded: true, editable: true }, async () => {
    fits(".editor-toolbar");
    check(getComputedStyle(get(".editor-shell")).boxShadow === "none", "nested editor surface");
    check(box(".editor-toolbar button").height >= 36, "short editing action");
    const content = get(".editor-content");
    get(".editor-toolbar button").focus();
    check(getComputedStyle(content).outlineWidth === "1px", "missing editable boundary");
    const editor = get(".editor-content .ProseMirror");
    editor.focus();
    await tick();
    check(document.activeElement === editor, "editor did not receive focus");
    check(getComputedStyle(content).outlineWidth === "2px", "missing writing focus indicator");
    check(getComputedStyle(get(".editor-statusbar")).borderTopWidth === "1px", "missing status separator");
  });
  pane.style.paddingInline = "30px";
  await test(Editor, { value: "Mira waited at the quay.", editable: true, onChange: () => {} }, async (width) => {
    if (width === 480) {
      flushSync(() => get('[aria-label="Find and replace"]').click());
      flushSync(() => get('[aria-label="Toggle replace"]').click());
      const input = get('[aria-label="Find"]');
      input.value = "Mira";
      input.dispatchEvent(new Event("input", { bubbles: true }));
      await wait(50);
    }
    [".editor-shell", ".editor-toolbar-actions", ".search-close", ".replace-row .search-action:last-child"].forEach(
      fits,
    );
  });
  pane.style.paddingInline = "";
  const appUpdates = new AppUpdates({
    projectRoot: () => "/example",
    confirm: (version) => {
      const copy = readStore(messages).settings;
      return confirmDialog({
        title: copy.installTitle(version),
        message: copy.installPrompt,
        confirmLabel: copy.installUpdate,
        cancelLabel: copy.later,
      });
    },
  });
  appUpdates.setChannel("alpha");
  appUpdates.lastSuccess = Date.now();
  appUpdates.error = "Could not reach GitHub. Check your internet connection and try again.";
  for (const [mode, language, overlay] of [
    ["dark", "ja"],
    ["light", "ja", { "accent-dark": "#624288" }],
    ["light", "en"],
  ]) {
    applyThemePreference(mode, document.documentElement, false, overlay);
    setDisplayLanguage(language);
    if (overlay) pane.style.setProperty("--type-control", "18px/1.5 system-ui");
    await test(
      Settings,
      { themePreference: mode, appUpdates, recentProjects: [], version: "0.1.0-beta.4" },
      async () => {
        [
          ".settings-layout",
          ".theme-options button.active",
          ".update-channel-options button.active",
          ".automatic",
          ".update-hint",
          ".update-actions",
          ".update-status",
          ".last-check",
        ].forEach(fits);
        get(".automatic input").focus();
        check(document.activeElement === get(".automatic input"), "automatic checks must accept focus");
        const checkButton = get(".update-actions .quiet-button");
        checkButton.focus();
        flushSync(() => (appUpdates.pending = "manual"));
        check(
          document.activeElement === checkButton && checkButton.ariaDisabled === "true",
          "lost focus while checking",
        );
        flushSync(() => (appUpdates.pending = null));
        for (const group of pane.querySelectorAll(".theme-options")) {
          const rows = new Set(
            [...group.querySelectorAll("button")].map((option) => option.getBoundingClientRect().top),
          );
          check(rows.size === 1, "Settings choices split across rows");
        }
        flushSync(() => {
          appUpdates.error = "";
          appUpdates.result = {
            current: "0.1.0-beta.4",
            latest: "v0.1.0-beta.12",
            newer: true,
            latestPrerelease: true,
            releaseChannel: "alpha",
            updateChannelPreference: "alpha",
            download: { kind: "available", id: "test" },
          };
        });
        for (const state of ["idle", "running", "network", "verified", "verification"]) {
          flushSync(() => {
            appUpdates.transfer = state;
            appUpdates.progress = { received: 3e6, total: 4e6, verifying: false };
          });
          [".update-status", ".last-check"].forEach(fits);
          if (state !== "verification") {
            fits(".transfer");
            fits(".transfer button");
            if (state === "idle") get(".transfer button").focus();
            check(document.activeElement === get(".transfer button"), "download action lost focus");
          }
          if (state === "running") {
            fits(".transfer progress");
            check(get(".transfer progress").position === 0.75, "incorrect download progress");
            const live = get('.transfer-status[role="status"][aria-atomic="true"]');
            check(live.textContent.includes("70%"), "missing download milestone");
            check(
              get(".transfer progress").getAttribute("aria-label") === readStore(messages).settings.downloading,
              "untranslated progress name",
            );
            flushSync(() => (appUpdates.progress = { received: 4e6, total: 4e6, verifying: true }));
            check(live.textContent.trim() === readStore(messages).settings.verifying, "verification not announced");
          }
          if (state === "verified") {
            fits(".transfer button:last-child");
            const dialog = mount(DialogHost, { target: pane });
            try {
              const install = get(".transfer button");
              install.click();
              await wait(70);
              check(document.activeElement === get(".dialog-confirm"), "install confirmation focus");
              check(get(".dialog-cancel").textContent.trim() === readStore(messages).settings.later, "Later label");
              window.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", cancelable: true }));
              check(document.activeElement === get(".dialog-close"), "Tab escaped the confirmation");
              window.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", shiftKey: true, cancelable: true }));
              check(document.activeElement === get(".dialog-confirm"), "Shift+Tab escaped the confirmation");
              window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
              await wait(70);
              check(
                !appUpdates.installing && appUpdates.transfer === "verified" && document.activeElement === install,
                "Escape must restore focus and retain the verified download",
              );
            } finally {
              await unmount(dialog);
            }
          }
          if (state === "verification")
            check(document.activeElement === get(".update-actions .download"), "verification failure lost focus");
        }
        flushSync(() => {
          appUpdates.transfer = "idle";
          appUpdates.result = null;
          appUpdates.error = "Could not reach GitHub. Check your internet connection and try again.";
        });
      },
    );
    pane.style.removeProperty("--type-control");
    for (const collapsed of [false, true]) {
      await test(
        AppSidebar,
        {
          ready: true,
          collapsed,
          settingsActive: false,
          workspaces: [],
          tools: [],
          recentProjects: [],
          updateNotice: "v0.1.0-beta.12",
          onDismissUpdate: () => {},
        },
        () => {
          [".rail-update", ".rail-update button", ".dismiss-update"].forEach(fits);
          get(".dismiss-update").click();
          check(document.activeElement === get(".rail-update + .rail-button"), "dismissal must focus Settings");
        },
      );
    }
  }
  await test(Fixture, { surface: "fields", person }, () => {
    fits(".project-layout");
    fits(".tab-bar");
    for (const tab of pane.querySelectorAll(".tab-bar button")) {
      flushSync(() => {
        tab.focus();
        tab.click();
      });
      fits(".workbench-toolbar");
      fits(".module-schema-panel");
      flushSync(() => get(".workbench-list .item-select").click());
      fits(".module-schema-panel");
      fits(".narrow-back");
      flushSync(() => get(".narrow-back").click());
      check(box(".project-nav").left >= 0, "Project navigation scrolled out");
    }
  });
  await test(Fixture, { surface: "wiki", person }, () => {
    [
      ".heading-nav",
      ".workspace-view-nav",
      ".article-grid",
      ".article-heading",
      ".article-body",
      ".kb-content",
    ].forEach(fits);
    check(
      box(".kb-article").width > 320 && box(".kb-rail").top >= box(".kb-article").bottom,
      "Wiki cards cover article",
    );
  });
  await test(Fixture, { surface: "home", person }, async (width) => {
    if (width === 480) await wait(240);
    [".kb-content", ".kb-home", ".kb-home .index"].forEach(fits);
    check(!pane.querySelector(".last-read"), "Wiki featured an unread page");
    check(get(".index button").textContent === person.name, "Wiki index lost the page");
  });
  await test(Fixture, { surface: "tree", person }, async () => {
    fits(".heading-nav");
    fits(".workspace-view-nav");
    await wait(600);
    get(".has-dock");
    const visible = () => {
      const node = box("[data-person-id]"),
        canvas = box(".canvas");
      check(canvas.bottom <= pane.clientHeight && canvas.height > 150, "canvas overflows");
      if (pane.querySelector(".dock"))
        check(box(".dock").top >= canvas.bottom && box(".dock").height > 150, "dock overlaps");
      check(
        node.width > 120 &&
          node.left >= canvas.left &&
          node.right <= canvas.right &&
          node.top >= canvas.top &&
          node.bottom <= canvas.bottom,
        "Tree card outside canvas " + JSON.stringify([node, canvas]),
      );
    };
    visible();
    flushSync(() => get('[aria-label="Close details"]').click());
    await wait(500);
    check(!pane.querySelector(".has-dock"), "not closed");
    get('[title="Fit to view"]').click();
    await wait(600);
    visible();
    get("[data-person-id]").dispatchEvent(new MouseEvent("click", { bubbles: true }));
    await wait(500);
    get(".has-dock");
    visible();
  });
  await checkTreeLink();
  for (const foldedCount of [1, 3]) {
    await test(GlobalToolbar, { ready: true, foldedCount }, () => {
      check(
        get(".switch-group").ariaLabel ===
          "Switch to other side (" + foldedCount + (foldedCount === 1 ? " tab)" : " tabs)"),
        "folded tab count",
      );
    });
  }
  const other = document.createElement("div");
  other.innerHTML = '<button data-guide="workspace-new">New person</button>';
  document.body.prepend(other);
  const button = document.createElement("button");
  button.dataset.guide = "workspace-new";
  button.textContent = "New event";
  pane.append(button);
  await test(
    Guide,
    {
      open: true,
      onPrimary: () => {},
      steps: timelineGuideSteps({ hasCollection: false, view: "events", mode: "tour" }),
    },
    async () => {
      const next = button.cloneNode(true);
      next.style.marginTop = pane.clientWidth / 3 + "px";
      get("button").replaceWith(next);
      await wait(120);
      const spot = box(".guide-spot");
      const hit = document.elementFromPoint(spot.x + spot.width / 2, spot.y + spot.height / 2);
      let created = false;
      next.onclick = () => {
        created = true;
      };
      hit?.click();
      check(created, "guide missed relocated New");
    },
  );
  other.remove();
  pane.replaceChildren();
  pane.style.width = "480px";
  webkit.messageHandlers.timeline.postMessage(480);
  await wait(100);
  check(innerWidth === 480, "Timeline viewport did not resize");
  await checkCalendarEditor();
  await profileSetup();
  await profileOverview();
  await shortSpans();
  await calendarRuler();
  await crowdedTimeline();
  for (const startsAt of ["1850-12-31", "1850-12-31T12:30:00"]) {
    const target = document.createElement("div");
    pane.append(target);
    const destroy = mountTimeline(target, {
      module: {
        id: "daena.timeline",
        schemas: [{ entityTypes: [{ id: "daena.timeline:event", name: "Event" }], fields: [] }],
      },
      mapsNavigationEnabled: async () => false,
      listEntities: async () => [{ id: "event", type: "daena.timeline:event", name: "Landfall" }],
      listOwnFields: async () => ({ startsAt }),
      listEnabledManifests: async () => [],
      listSharedFields: async () => [],
      listRelationships: async () => [],
    });
    await wait(450);
    const scale = () => {
      const ticks = [...target.querySelectorAll(".vis-time-axis .vis-text.vis-minor")].filter(
        (el) => el.textContent !== "0",
      );
      const labels = ticks.map((el) => el.textContent);
      const middle = ticks.slice(1, -1);
      check(
        middle.length > 0 && middle.every((el) => el.scrollWidth <= el.clientWidth + 1),
        "clipped middle ticks " + middle.map((el) => el.textContent + " " + el.scrollWidth + "/" + el.clientWidth),
      );
      check(labels.length > 1 && new Set(labels).size === labels.length, "repeated ticks " + labels);
      check(
        labels.every((label) => label.includes(":") === startsAt.includes("T")),
        "wrong scale " + labels,
      );
    };
    scale();
    get(".timeline-event-card").click();
    await wait(400);
    scale();
    for (let i = 0; i < 3; i++) {
      get('[aria-label="Zoom out"]').click();
      await wait(550);
    }
    get('[aria-label="Fit timeline to visible items"]').click();
    await wait(450);
    scale();
    pane.style.width = "522px";
    webkit.messageHandlers.timeline.postMessage(522);
    await wait(350);
    check(innerWidth === 522, "Timeline viewport did not expand to 522px");
    scale();
    get('[aria-label="Fit timeline to visible items"]').click();
    await wait(450);
    scale();
    pane.style.width = "480px";
    webkit.messageHandlers.timeline.postMessage(480);
    await wait(150);
    destroy();
    target.remove();
  }
  webkit.messageHandlers.result.postMessage(failures.join("\n") || "Split layout checks passed");
}
run().catch((e) => webkit.messageHandlers.result.postMessage(String(e) + " " + e.stack));
