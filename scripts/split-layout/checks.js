import { mount, unmount, flushSync } from "svelte";
import { mountTimeline } from "../../packages/modules/timeline/src/index.ts";
import "vis-timeline/styles/vis-timeline-graph2d.min.css";
import Fixture from "./Fixture.svelte";
import SandboxView from "$lib/plugins/SandboxView.svelte";
import { reserveMenuSpace } from "$lib/plugins/popover-overlap.ts";
import Settings from "$lib/SettingsView.svelte";
import Editor from "$lib/editor/RichTextEditor.svelte";
import GlobalToolbar from "$lib/shell/GlobalToolbar.svelte";
import Guide from "$lib/guides/WorkspaceGuide.svelte";
import { timelineGuideSteps } from "$lib/guides/timeline.ts";
import "$lib/shell/controls.css";

const person = { id: "m", name: "Mira Vale", type: "daena.lore:person", entity_type: "daena.lore:person" };
let nativeBounds;
let nativeVisible;
window.__TAURI_INTERNALS__ = {
  invoke: async (cmd, args) => {
    if (cmd === "plugin_mount_webview" || cmd === "plugin_resize_webview") nativeBounds = args.bounds;
    if (cmd === "plugin_set_webview_visible") nativeVisible = args.visible;
    if (cmd === "project_get_entity") return person;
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
async function run() {
  pane.style.display = "flex";
  pane.style.flexDirection = "column";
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
  await test(
    Settings,
    { themePreference: "system", updateChannelPreference: "alpha", defaultSwatch: {}, recentProjects: [] },
    () => {
      [".settings-layout", ".theme-options button.active", ".update-channel-options button.active"].forEach(fits);
    },
  );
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
      ".workspace-topbar-nav",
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
  await test(Fixture, { surface: "home", person }, () => {
    [".kb-content", ".kb-home", ".home-hero"].forEach(fits);
  });
  await test(Fixture, { surface: "tree", person }, async () => {
    fits(".family-topbar-nav");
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
  webkit.messageHandlers.timeline.postMessage("narrow");
  await wait(100);
  check(innerWidth === 480, "Timeline viewport did not resize");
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
    const ticks = () =>
      [...target.querySelectorAll(".vis-time-axis .vis-text.vis-minor")]
        .filter((el) => el.textContent !== "0")
        .map((el) => el.textContent);
    const scale = () => {
      const labels = ticks();
      check(labels.length > 1 && new Set(labels).size === labels.length, "repeated ticks " + labels);
      check(
        labels.every((label) => label.includes("T") === startsAt.includes("T")),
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
    destroy();
    target.remove();
  }
  webkit.messageHandlers.result.postMessage(failures.join("\n") || "Split layout checks passed");
}
run().catch((e) => webkit.messageHandlers.result.postMessage(String(e) + " " + e.stack));
