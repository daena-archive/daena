import { appendMapAction } from "../../map-action.ts";
import { translatePluginText as t } from "../../plugin-i18n.ts";
import { get } from "svelte/store";
import { schemaLabels } from "../../projection-labels.ts";
import { messages } from "../../../../src/lib/i18n/index.ts";
import { loreTypeLabel } from "../../../../src/lib/i18n/lore-labels.ts";
import type { Core, ElementDefinition, NodeSingular } from "cytoscape";
import { bindGraphNavigation } from "./graph-navigation.ts";
import type { LoreEntityRef, LoreGraphSource, LoreRelationshipRef } from "./projection-source.ts";

import { graphLabels, typeIcon } from "./graph-labels.ts";
import { relationshipDescription } from "../../relationship-copy.ts";

function displayType(type: string | null) {
  return type?.trim() || "entity";
}

function verb(type: string) {
  switch (type) {
    case "family_parent_of":
      return t("parent of");
    case "family_partner_with":
      return t("partners");
    case "family_member_of":
      return t("member of");
    case "born_in":
      return t("born in");
    case "created_by":
      return t("created by");
    case "affiliated_with":
      return t("affiliated with");
    case "owned_by":
      return t("owned by");
    case "led_by":
      return t("led by");
    case "based_in":
      return t("based in");
    case "originates_from":
      return t("originates from");
    default:
      return get(schemaLabels).relationship(type);
  }
}

function createGraphStyles(): HTMLStyleElement {
  const style = document.createElement("style");
  style.textContent = `
    .lore-graph-shell { display: grid; grid-template-columns: minmax(0, 1fr); gap: 0; }
    .lore-graph-toolbar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 14px; border-bottom: 1px solid var(--line); background: var(--surface); }
    .lore-graph-toolbar-actions { display: flex; flex-wrap: wrap; gap: 7px; }
    .lore-graph-toolbar button, .lore-graph-toolbar summary {
      box-sizing: border-box; display: inline-flex; align-items: center; min-height: var(--control-min-height, 36px);
    }
    .lore-graph-toolbar button { border: 1px solid var(--control-border); border-radius: 6px; padding: 6px 9px; background: var(--surface); color: var(--secondary-ink); font: 600 13px Inter, ui-sans-serif, system-ui, sans-serif; min-height: var(--control-min-height); cursor: pointer; }
    .lore-graph-toolbar button:hover, .lore-graph-toolbar button:focus-visible { border-color: var(--accent); color: var(--link-ink);  }
    .lore-graph-legend { display: flex; flex-wrap: wrap; gap: 7px; min-width: 0; color: var(--secondary-ink); font: 13px Inter, ui-sans-serif, system-ui, sans-serif; }
    .lore-graph-legend-item { display: inline-flex; align-items: center; gap: 5px; margin: 0; padding: 4px 8px; border: 1px solid var(--control-border); border-radius: 999px; background: var(--surface); color: var(--secondary-ink); font: 600 13px Inter, ui-sans-serif, system-ui, sans-serif; min-height: var(--control-min-height); cursor: pointer; }
    .lore-graph-legend-item:hover, .lore-graph-legend-item:focus-visible { border-color: var(--accent); color: var(--link-ink);  }
    .lore-graph-legend-item.is-hidden { opacity: 0.45; border-style: dashed; color: var(--secondary-ink); }
    .graph-icon { display: inline-flex; color: var(--day-icon); }
    :root[data-theme=dark] .graph-icon { color: var(--night-icon); }
    .lore-graph-relations { position: relative; }
    .lore-graph-relations summary { list-style: none; border: 1px solid var(--control-border); border-radius: 6px; padding: 6px 9px; background: var(--surface); color: var(--secondary-ink); font: 600 13px Inter, ui-sans-serif, system-ui, sans-serif; min-height: var(--control-min-height); cursor: pointer; }
    .lore-graph-relations summary::-webkit-details-marker { display: none; }
    .lore-graph-relations summary:hover, .lore-graph-relations summary:focus-visible { border-color: var(--accent); color: var(--link-ink);  }
    .lore-graph-relations[open] summary { border-color: var(--accent); color: var(--link-ink); }
    .lore-graph-relations-menu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 8; display: grid; gap: 2px; min-width: 220px; max-width: min(320px, 70vw); max-height: min(50vh, 320px); overflow: auto; padding: 8px; border: 1px solid var(--control-border); border-radius: 10px; background: var(--surface); box-shadow: 0 10px 28px color-mix(in srgb, var(--ink, #302c26) 16%, transparent); }
    .lore-graph-relations-option { display: flex; align-items: center; gap: 8px; margin: 0; padding: 6px 8px; border-radius: 6px; color: var(--secondary-ink); font: 600 13px Inter, ui-sans-serif, system-ui, sans-serif; min-height: var(--control-min-height); cursor: pointer; }
    .lore-graph-relations-option:hover { background: var(--surface-warm); color: var(--link-ink); }
    .lore-graph-relations-option input { margin: 0; }
    .lore-graph-canvas { position: relative; overflow: clip; isolation: isolate; height: min(62vh, 620px); min-height: 380px; background: var(--surface); }
    .graph-labels { position: absolute; inset: 0; pointer-events: none; transform-origin: top left; z-index: 3; }
    .graph-person, .graph-labels em { position: absolute; left: 0; top: 0; text-align: center; border: none; background: transparent; color: var(--ink); }
    .graph-person { display: grid; justify-items: center; gap: 5px; padding: 6px; font: 500 21px/1.16 var(--font-display, Georgia, serif); }
    .graph-person > span, .graph-person small { max-width: 100%; min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
    .graph-person small { display: flex; gap: 5px; align-items: center; color: var(--secondary-ink); font: 13px/1.25 system-ui, sans-serif; }
    .graph-person[aria-pressed=true] { color: var(--link-ink); font-size: 23px; }
    .graph-person:focus-visible { outline: 2px solid var(--focus-ring-strong); outline-offset: 6px; }
    .graph-labels.overview .graph-person small { display: none; }
    .graph-labels.overview .graph-person { background: var(--surface); border-radius: var(--control-radius); padding: 2px; }
    .graph-labels.overview .graph-person[aria-pressed=true] { background: var(--selection-bg); }
    .graph-person.crowded:not(:focus-visible) > span { opacity: 0; }
    .graph-labels.overview .graph-person.crowded { background: transparent; }
    .graph-person.crowded::before { content: ""; position: absolute; inset: 50% auto auto 50%; background: currentColor; width: 10px; height: 10px; border-radius: 50%; transform: translate(-50%, -50%); }
    .graph-person[hidden] { display: none; }
    .graph-person.faded { opacity: .35; }
    .graph-labels em { transform: translate(-50%, -50%) scale(var(--verb-scale)); background: var(--surface); color: var(--ink); padding: 2px 6px; font: italic 17px/1.25 var(--font-display, Georgia, serif); white-space: nowrap; }
    .lore-graph-details { display: grid; gap: 7px; min-height: 55px; padding: 12px 15px; border-top: 1px solid var(--line); background: var(--surface); color: var(--secondary-ink); font: 14px/1.45 Inter, ui-sans-serif, system-ui, sans-serif; }
    .lore-graph-details strong { color: var(--ink); font: 500 16px/1.1 var(--font-display, Georgia, serif); }
    .lore-graph-details small { color: var(--secondary-ink); }
    .lore-graph-details-list { display: flex; flex-wrap: wrap; gap: 5px 10px; margin: 0; padding: 0; list-style: none; }
    .lore-graph-details-list li { padding: 4px 0; overflow-wrap: anywhere; flex: 1 1 280px; }
    .lore-graph-map-button { width: fit-content; padding: 5px 9px; border: 1px solid var(--control-border); border-radius: 6px; background: var(--surface); color: var(--secondary-ink); font: 600 13px Inter, ui-sans-serif, system-ui, sans-serif; min-height: var(--control-min-height); cursor: pointer; }
    .lore-graph-map-button:hover, .lore-graph-map-button:focus-visible { border-color: var(--accent); color: var(--link-ink);  }
    .lore-graph-shell [hidden] { display:none; }
    .lore-graph-empty { margin: 0; padding: 28px 18px; color: var(--secondary-ink); font: 12px/1.5 Inter, ui-sans-serif, system-ui, sans-serif; }
    @media (max-width: 760px) {
      .lore-graph-toolbar { align-items: flex-start; flex-direction: column; }
      .lore-graph-canvas { height: 420px; min-height: 320px; }
    }
  `;
  return style;
}

function compareEntities(left: LoreEntityRef, right: LoreEntityRef) {
  return left.name.localeCompare(right.name) || left.id.localeCompare(right.id);
}

function stablePositions(entities: LoreEntityRef[]): Map<string, { x: number; y: number }> {
  const columns = Math.max(3, Math.ceil(Math.sqrt(entities.length)));
  const columnWidth = 360;
  const rowHeight = 270;
  const originX = 220;
  const originY = 170;
  return new Map(
    [...entities].sort(compareEntities).map((entity, index) => [
      entity.id,
      {
        x: originX + (index % columns) * columnWidth,
        y: originY + Math.floor(index / columns) * rowHeight,
      },
    ]),
  );
}

// For a single small neighbourhood leave a clear corridor on each side
// of the hub for verbs. Include filtered links so toggling them is stable.
function placeSmallNeighbourhood(graph: Core) {
  const nodes = graph.nodes();
  if (nodes.length < 3 || nodes.length > 9 || graph.edges().length !== nodes.length - 1) return false;
  const hub = nodes.filter((node) => node.neighborhood("node").length === nodes.length - 1)[0];
  if (!hub) return false;
  const neighbours = nodes
    .toArray()
    .filter((node) => node.id() !== hub.id())
    .sort((a, b) => Number(a.edgesTo(hub).empty()) - Number(b.edgesTo(hub).empty()) || a.id().localeCompare(b.id()));
  const rows = Math.ceil(neighbours.length / 2);
  graph.batch(() => {
    hub.position({ x: 0, y: 0 });
    neighbours.forEach((node, i) => {
      const left = i < rows;
      const count = left ? rows : neighbours.length - rows;
      const row = left ? i : i - rows;
      node.position({ x: left ? -335 : 335, y: (row - (count - 1) / 2) * (count === 2 ? 320 : 190) });
    });
  });
  return true;
}

// Fit centre positions to the canvas once, before collision resolution.
// Never change the author's positions on zoom, filter or refresh.
function spreadAcrossCanvas(graph: Core) {
  const nodes = graph.nodes().not(".type-hidden");
  if (nodes.length < 3 || !graph.height() || !graph.width()) return;
  const bounds = nodes.boundingBox({ includeLabels: false });
  const aspect = graph.width() / graph.height();
  const rotate = bounds.w > bounds.h !== aspect > 1;
  const area = nodes.length * 260 * 180;
  const width = Math.sqrt(area * aspect);
  const height = width / aspect;
  nodes.positions((node) => {
    const { x, y } = node.position();
    const u = (x - bounds.x1) / bounds.w;
    const v = (y - bounds.y1) / bounds.h;
    return { x: (rotate ? v : u) * width, y: (rotate ? 1 - u : v) * height };
  });
}

function separateOverlappingNodes(graph: Core) {
  // A sweep along x bounds the candidate set without repeatedly measuring
  // Cytoscape labels or invalidating incident edges during relaxation.
  const boxes = graph.nodes().map((node) => ({
    node,
    ...node.position(),
    width: node.outerWidth() + 36,
    height: node.outerHeight() + 36,
  }));
  const maxWidth = Math.max(...boxes.map((box) => box.width));
  for (let pass = 0; pass < 32; pass++) {
    boxes.sort((a, b) => a.x - b.x);
    let moved = false;
    for (let i = 0; i < boxes.length; i++) {
      const a = boxes[i];
      for (let j = i + 1; j < boxes.length; j++) {
        const b = boxes[j];
        if (b.x - a.x >= maxWidth) break;
        const dx = (a.width + b.width) / 2 - Math.abs(a.x - b.x);
        const dy = (a.height + b.height) / 2 - Math.abs(a.y - b.y);
        if (dx < 0.1 || dy < 0.1) continue;
        const axis = dx < dy ? "x" : "y";
        const shift = (Math.min(dx, dy) / 2) * (a[axis] <= b[axis] ? 1 : -1);
        a[axis] -= shift;
        b[axis] += shift;
        moved = true;
      }
    }
    if (!moved) break;
  }
  graph.batch(() => {
    for (const { node, x, y } of boxes) node.position({ x, y });
  });
}

function graphElements(
  entities: LoreEntityRef[],
  relationships: LoreRelationshipRef[],
  positions: Map<string, { x: number; y: number }>,
  symmetric: Set<string>,
): ElementDefinition[] {
  return [
    ...entities.map((entity) => ({
      group: "nodes" as const,
      position: positions.get(entity.id),
      data: {
        id: entity.id,
        label: entity.name,
        type: entity.type ?? "",
        typeLabel: displayType(entity.type),
        width: Math.max(152, Math.min(240, entity.name.length * 12 + 32)),
      },
    })),
    ...relationships.map((relationship) => ({
      group: "edges" as const,
      data: {
        id: relationship.id,
        source: relationship.sourceId,
        target: relationship.targetId,
        label: verb(relationship.type),
        symmetric: symmetric.has(relationship.type),
        relationType: relationship.type,
      },
    })),
  ];
}

function isGraphNode(value: NodeSingular | LoreEntityRef): value is NodeSingular {
  return typeof (value as NodeSingular).id === "function";
}

function renderSelection(
  details: HTMLElement,
  nodeOrEntity: NodeSingular | LoreEntityRef,
  entities: Map<string, LoreEntityRef>,
  relationships: LoreRelationshipRef[],
  source: LoreGraphSource,
  hiddenRelationTypes: Set<string>,
  typeNames: Map<string, string>,
  hiddenTypes: Set<string>,
) {
  const entity = isGraphNode(nodeOrEntity) ? entities.get(nodeOrEntity.id()) : nodeOrEntity;
  if (!entity) return;
  const connected = relationships
    .filter(
      (relationship) =>
        !hiddenRelationTypes.has(relationship.type) &&
        (relationship.sourceId === entity.id || relationship.targetId === entity.id),
    )
    .map((relationship) => {
      const otherId = relationship.sourceId === entity.id ? relationship.targetId : relationship.sourceId;
      const other = entities.get(otherId);
      if (!other || hiddenTypes.has(displayType(other.type))) return null;
      return relationshipDescription(
        relationship.type,
        entities.get(relationship.sourceId)!.name,
        entities.get(relationship.targetId)!.name,
        get(schemaLabels).relationship(relationship.type),
      );
    })
    .filter((label): label is string => Boolean(label));
  details.replaceChildren();
  const name = document.createElement("strong");
  name.textContent = entity.name;
  const type = document.createElement("small");
  type.textContent = t(connected.length === 1 ? "{type} · {count} connection" : "{type} · {count} connections", {
    type: typeNames.get(displayType(entity.type)) ?? get(schemaLabels).type(entity.type),
    count: connected.length,
  });
  const actionRow = document.createElement("div");
  actionRow.className = "lore-graph-toolbar-actions";
  details.append(name, type, actionRow);
  void appendMapAction(actionRow, source, entity.id, "lore-graph-map-button");
  if (connected.length === 0) return;
  const list = document.createElement("ul");
  list.className = "lore-graph-details-list";
  for (const label of connected) {
    const item = document.createElement("li");
    item.textContent = label;
    list.append(item);
  }
  details.append(list);
}

function applyNeighborhoodHighlight(graph: Core, node: NodeSingular | null) {
  graph.elements().removeClass("faded related");
  if (!node || node.hasClass("type-hidden")) return;
  const neighborhood = node.closedNeighborhood().not(".type-hidden");
  graph.elements().not(".type-hidden").difference(neighborhood).addClass("faded");
  node.connectedEdges().not(".type-hidden").addClass("related");
}

function applyGraphVisibility(graph: Core, hiddenTypes: Set<string>, hiddenRelationTypes: Set<string>) {
  graph.nodes().forEach((node) => {
    const hidden = hiddenTypes.has(String(node.data("typeLabel") ?? "entity"));
    node.toggleClass("type-hidden", hidden);
    if (hidden) node.removeClass("hovered selected");
  });
  graph.edges().forEach((edge) => {
    const hidden =
      hiddenRelationTypes.has(String(edge.data("relationType") ?? "")) ||
      edge.source().hasClass("type-hidden") ||
      edge.target().hasClass("type-hidden");
    edge.toggleClass("type-hidden", hidden);
    if (hidden) edge.removeClass("related selected");
  });
}

export function mountLoreGraph(element: HTMLElement, source: LoreGraphSource) {
  let cancelled = false;
  let graph: Core | null = null;
  let listeners = new AbortController();
  let generation = 0;
  const style = createGraphStyles();
  const hiddenTypes = new Set<string>();
  const hiddenRelationTypes = new Set<string>();
  const render = async () => {
    const current = ++generation;
    const entityTypes = source.module.schemas.flatMap((schema) =>
      schema.entityTypes.map((entityType) => entityType.id),
    );
    const typeNameMap = new Map(
      source.module.schemas.flatMap((schema) =>
        schema.entityTypes.map((entityType) => [
          entityType.id,
          source.module.id === "daena.lore"
            ? loreTypeLabel(get(messages).loreTypes, entityType.id, entityType.name)
            : entityType.name,
        ]),
      ),
    );
    const loading = performance.now();
    const entities = await source.listEntities(entityTypes);
    const entityMap = new Map(entities.map((entity) => [entity.id, entity]));
    const links = new Map<string, LoreRelationshipRef>();
    const lists = await Promise.all(entities.map((entity) => source.listRelationships(entity.id)));
    if (cancelled || current !== generation) return;
    performance.measure("graph:load", { start: loading });
    for (const list of lists) {
      for (const link of list) {
        if (entityMap.has(link.sourceId) && entityMap.has(link.targetId)) links.set(link.id, link);
      }
    }
    const relationships = [...links.values()].sort((left, right) => left.id.localeCompare(right.id));
    const positions = stablePositions(entities);
    const added = graph && entities.some((entity) => graph!.getElementById(entity.id).empty());
    const camera = graph && { zoom: graph.zoom(), pan: { ...graph.pan() } };
    const selection = graph?.nodes(".selected")[0]?.id();
    graph?.nodes().forEach((node) => {
      positions.set(node.id(), { ...node.position() });
    });
    listeners.abort();
    listeners = new AbortController();
    graph?.destroy();
    graph = null;

    element.replaceChildren();
    element.className = "projection-graph";
    const shell = document.createElement("div");
    shell.className = "lore-graph-shell";
    if (!entities.length) {
      source.reportSurfaceMeta?.({
        subtitle: "",
      });
    }
    shell.append(style);

    if (entities.length === 0) {
      const empty = document.createElement("p");
      empty.className = "lore-graph-empty";
      empty.textContent = t("Add a Lore entry in Library to start the graph.");
      shell.append(empty);
      element.append(shell);
      return;
    }

    const toolbar = document.createElement("div");
    toolbar.className = "lore-graph-toolbar";
    const legend = document.createElement("div");
    legend.className = "lore-graph-legend";
    const typeNames = [...new Set(entities.map((entity) => displayType(entity.type)))].sort();
    const definitions = source.module.schemas.flatMap((schema) => schema.entityTypes);
    const symmetric = new Set(["family_partner_with", "house_allied_with", "house_rival_of"]);
    for (const schema of source.module.schemas) {
      for (const field of schema.fields) {
        if (
          field.relationshipType &&
          (field.relationshipDirection === "undirected" || field.relationshipConstraints?.unique === "undirected")
        )
          symmetric.add(field.relationshipType);
      }
    }
    const relationTypes = [...new Set(relationships.map((relationship) => relationship.type))].sort();
    const legendButtons = new Map<string, HTMLButtonElement>();
    for (const type of typeNames) {
      const legendItem = document.createElement("button");
      legendItem.type = "button";
      legendItem.className = "lore-graph-legend-item";
      legendItem.setAttribute("aria-pressed", "true");
      legendItem.title = typeNameMap.get(type) ?? get(schemaLabels).type(type);
      const swatch = typeIcon(
        definitions.find((entry) => entry.id === type),
        source.module.id,
        listeners.signal,
      );
      if (hiddenTypes.has(type)) {
        legendItem.classList.add("is-hidden");
        legendItem.setAttribute("aria-pressed", "false");
      }
      const label = document.createElement("span");
      label.textContent = typeNameMap.get(type) ?? get(schemaLabels).type(type);
      legendItem.append(swatch, label);
      legendButtons.set(type, legendItem);
      legend.append(legendItem);
    }
    const actions = document.createElement("div");
    actions.className = "lore-graph-toolbar-actions";
    const relationInputs = new Map<string, HTMLInputElement>();
    const relationsMenu = document.createElement("details");
    const relationsSummary = document.createElement("summary");
    const syncRelationsSummary = () => {
      const hiddenCount = hiddenRelationTypes.size;
      relationsSummary.textContent =
        hiddenCount > 0 ? t("Relations · {count} hidden", { count: hiddenCount }) : t("Relations");
    };
    if (relationTypes.length > 0) {
      relationsMenu.className = "lore-graph-relations";
      relationsSummary.textContent = t("Relations");
      const menu = document.createElement("div");
      menu.className = "lore-graph-relations-menu";
      menu.setAttribute("role", "group");
      menu.setAttribute("aria-label", t("Relations"));
      for (const type of relationTypes) {
        const option = document.createElement("label");
        option.className = "lore-graph-relations-option";
        option.title = get(schemaLabels).relationship(type);
        const input = document.createElement("input");
        input.type = "checkbox";
        input.checked = !hiddenRelationTypes.has(type);
        const label = document.createElement("span");
        label.textContent = get(schemaLabels).relationship(type);
        option.append(input, label);
        relationInputs.set(type, input);
        menu.append(option);
      }
      relationsMenu.append(relationsSummary, menu);
      syncRelationsSummary();
      document.addEventListener(
        "pointerdown",
        (event) => {
          if (!relationsMenu.open) return;
          if (event.target instanceof Node && relationsMenu.contains(event.target)) return;
          relationsMenu.open = false;
        },
        { signal: listeners.signal },
      );
      actions.append(relationsMenu);
    }
    const zoomOutButton = document.createElement("button");
    zoomOutButton.type = "button";
    zoomOutButton.textContent = "−";
    zoomOutButton.setAttribute("aria-label", t("Zoom out"));
    zoomOutButton.title = t("Zoom out");
    const zoomInButton = document.createElement("button");
    zoomInButton.type = "button";
    zoomInButton.textContent = "+";
    zoomInButton.setAttribute("aria-label", t("Zoom in"));
    zoomInButton.title = t("Zoom in");
    const fitButton = document.createElement("button");
    fitButton.type = "button";
    fitButton.textContent = t("Fit graph");
    const layoutButton = document.createElement("button");
    layoutButton.type = "button";
    layoutButton.textContent = t("Rearrange");
    actions.append(zoomOutButton, zoomInButton, fitButton, layoutButton);
    toolbar.append(legend, actions);
    shell.append(toolbar);

    const canvas = document.createElement("div");
    canvas.className = "lore-graph-canvas";
    shell.append(canvas);
    const details = document.createElement("div");
    details.className = "lore-graph-details";
    const hint = document.createElement("small");
    const mac = /Mac|iPhone|iPad/.test(navigator.platform);
    hint.textContent = !relationships.length
      ? t("Add a relationship in Details to connect these entries.")
      : t(
          "Hover or select an entity to inspect its connections. {modifier}-click or middle-click to open it in a new tab. Click a type to show or hide it. Use Relations to filter connection types.",
          { modifier: mac ? "⌘" : "Ctrl" },
        );
    details.append(hint);
    shell.append(details);
    element.append(shell);

    const { default: createCytoscape } = await import("cytoscape");
    if (cancelled || current !== generation) return;
    const layoutOptions = {
      animate: false,
      fit: false,
      padding: 72,
      randomize: false,
      avoidOverlap: true,
      nodeDimensionsIncludeLabels: true,
      componentSpacing: 88,
      nodeRepulsion: 18000,
      nodeOverlap: 56,
      idealEdgeLength: 340,
      edgeElasticity: 0.18,
      gravity: 0.55,
      numIter: 3000,
    };
    const palette = window.getComputedStyle(element);
    const color = (token: string) => palette.getPropertyValue("--" + token).trim();
    graph = createCytoscape({
      container: canvas,
      elements: graphElements(entities, relationships, positions, symmetric),
      layout: { name: "preset", fit: false },
      minZoom: 0.04,
      maxZoom: 3,
      wheelSensitivity: 0.18,
      style: [
        {
          selector: "node",
          style: {
            "background-opacity": 0,
            width: "data(width)",
            height: 78,
            shape: "round-rectangle",
            "overlay-opacity": 0,
          },
        },
        {
          selector: "edge",
          style: {
            width: 1.5,
            "line-color": color("control-border"),
            "target-arrow-color": color("control-border"),
            "target-arrow-shape": "triangle",
            "curve-style": "bezier",
            "overlay-opacity": 0,
          },
        },
        { selector: "edge[?symmetric]", style: { "target-arrow-shape": "none" } },
        {
          selector: "edge.related",
          style: {
            width: 2,
            "line-color": color("accent"),
            "target-arrow-color": color("accent"),
          },
        },
        { selector: ".faded", style: { opacity: 0.16 } },
        {
          selector: "node.selected",
          style: {
            "background-color": color("selection-bg"),
            "background-opacity": 1,
            "border-width": 2,
            "border-color": color("link-ink"),
          },
        },
        { selector: ".type-hidden", style: { display: "none" } },
      ],
    });
    const visibleElements = () => graph!.elements().not(".type-hidden");
    const arrangeGraph = () => {
      if (!graph) return;
      const hasVisibleEdges = graph.edges().not(".type-hidden").length > 0;
      const placement = performance.now();
      if (!placeSmallNeighbourhood(graph)) {
        graph.layout({ ...layoutOptions, name: hasVisibleEdges ? "cose" : "grid" }).run();
        if (hasVisibleEdges) spreadAcrossCanvas(graph);
      }
      performance.measure("graph:placement", { start: placement });
      const overlap = performance.now();
      separateOverlappingNodes(graph);
      performance.measure("graph:overlap", { start: overlap });
      const visible = visibleElements();
      if (visible.length > 0) graph.fit(visible, 48);
    };

    const resetFilters = document.createElement("button");
    resetFilters.type = "button";
    resetFilters.textContent = t("Show all");
    resetFilters.onclick = () => {
      hiddenTypes.clear();
      hiddenRelationTypes.clear();
      for (const [type, button] of legendButtons) {
        button.classList.remove("is-hidden");
        button.setAttribute("aria-pressed", "true");
        button.title = typeNameMap.get(type) ?? get(schemaLabels).type(type);
      }
      for (const input of relationInputs.values()) input.checked = true;
      syncRelationsSummary();
      syncGraphVisibility();
    };
    const empty = document.createElement("p");
    empty.className = "lore-graph-empty";
    empty.textContent = t("All entity types are hidden.");
    empty.append(" ", resetFilters);
    shell.insertBefore(empty, canvas);
    const syncGraphVisibility = () => {
      if (!graph) return;
      applyGraphVisibility(graph, hiddenTypes, hiddenRelationTypes);
      const count = graph.nodes().not(".type-hidden").length;
      const links = graph.edges().not(".type-hidden").length;
      source.reportSurfaceMeta?.({
        subtitle: t("{nodes} of {totalNodes} entities · {edges} of {totalEdges} links visible", {
          nodes: count,
          totalNodes: entities.length,
          edges: links,
          totalEdges: relationships.length,
        }),
      });
      empty.hidden = count > 0;
      canvas.hidden = !count;
      details.hidden = !count;
      if (count) graph.resize();
      const selected = graph.nodes("node.selected").not(".type-hidden");
      if (selected.length === 0) {
        graph.elements().removeClass("selected");
        applyNeighborhoodHighlight(graph, null);
        details.replaceChildren(hint);
      } else {
        applyNeighborhoodHighlight(graph, selected[0]);
        renderSelection(
          details,
          selected[0],
          entityMap,
          relationships,
          source,
          hiddenRelationTypes,
          typeNameMap,
          hiddenTypes,
        );
      }
    };
    if (selection) graph.getElementById(selection).addClass("selected");
    syncGraphVisibility();
    if (camera) {
      if (added) separateOverlappingNodes(graph);
      graph.viewport(camera);
    } else arrangeGraph();
    // Cytoscape sizes itself to the container when it is created and again on resize,
    // but its resize never refits the viewport. The graph can be mounted while the
    // webview is still settling, so keep refitting to the container's final size until
    // the user pans or zooms.
    let viewportTouched = !!camera;
    const touchViewport = () => {
      viewportTouched = true;
    };
    const fitVisible = () => {
      if (!graph) return;
      const visible = visibleElements();
      if (visible.length > 0) graph.fit(visible, 48);
    };
    const resizeObserver = new ResizeObserver(() => {
      if (!graph) return;
      graph.resize();
      if (!viewportTouched && graph.width() > 0 && graph.height() > 0) fitVisible();
    });
    resizeObserver.observe(canvas);
    listeners.signal.addEventListener("abort", () => resizeObserver.disconnect());
    canvas.addEventListener(
      "pointermove",
      (event) => {
        if (event.buttons !== 0) touchViewport();
      },
      { signal: listeners.signal },
    );
    canvas.addEventListener("wheel", touchViewport, { passive: true, signal: listeners.signal });

    for (const [type, legendItem] of legendButtons) {
      legendItem.onclick = () => {
        if (hiddenTypes.has(type)) {
          hiddenTypes.delete(type);
          legendItem.classList.remove("is-hidden");
          legendItem.setAttribute("aria-pressed", "true");
          legendItem.title = typeNameMap.get(type) ?? get(schemaLabels).type(type);
        } else {
          hiddenTypes.add(type);
          legendItem.classList.add("is-hidden");
          legendItem.setAttribute("aria-pressed", "false");
          legendItem.title = typeNameMap.get(type) ?? get(schemaLabels).type(type);
        }
        syncGraphVisibility();
      };
    }
    for (const [type, input] of relationInputs) {
      input.onchange = () => {
        if (input.checked) hiddenRelationTypes.delete(type);
        else hiddenRelationTypes.add(type);
        syncRelationsSummary();
        syncGraphVisibility();
      };
    }

    const zoomGraph = (factor: number) => {
      if (!graph) return;
      touchViewport();
      graph.zoom({
        level: Math.min(graph.maxZoom(), Math.max(graph.minZoom(), graph.zoom() * factor)),
        renderedPosition: { x: graph.width() / 2, y: graph.height() / 2 },
      });
    };
    zoomInButton.onclick = () => zoomGraph(1.4);
    zoomOutButton.onclick = () => zoomGraph(1 / 1.4);
    fitButton.onclick = fitVisible;
    layoutButton.onclick = () => {
      if (!graph) return;
      graph.nodes().forEach((node) => {
        const position = positions.get(node.id());
        if (position) node.position(position);
      });
      arrangeGraph();
    };
    graph.on("mouseover", "node", (event) => {
      const node = event.target;
      if (node.hasClass("type-hidden")) return;
      node.addClass("hovered");
      applyNeighborhoodHighlight(graph!, node);
    });
    graph.on("mouseout", "node", (event) => {
      event.target.removeClass("hovered");
      const selected = graph!.nodes("node.selected").not(".type-hidden");
      applyNeighborhoodHighlight(graph!, selected.length > 0 ? selected[0] : null);
    });
    const inspect = (node: NodeSingular) => {
      graph!.elements().removeClass("selected");
      node.addClass("selected");
      node.connectedEdges().not(".type-hidden").addClass("selected");
      renderSelection(details, node, entityMap, relationships, source, hiddenRelationTypes, typeNameMap, hiddenTypes);
      applyNeighborhoodHighlight(graph!, node);
    };
    const open = (entityId: string) => {
      void source.openEntityInNewTab(entityId).catch((cause) => {
        console.warn("World graph entry could not be opened", cause);
      });
    };
    bindGraphNavigation(canvas, graph, mac, listeners.signal, inspect, open);
    graphLabels(canvas, graph, legendButtons, inspect, open, listeners.signal);
    graph.on("tap", (event) => {
      if (event.target !== graph) return;
      graph!.elements().removeClass("selected");
      applyNeighborhoodHighlight(graph!, null);
      details.replaceChildren(hint);
    });
  };
  const refreshLanguage = () =>
    render().catch((cause) => {
      if (cancelled) return;
      const message = cause instanceof Error ? cause.message : String(cause);
      const error = document.createElement("p");
      error.className = "lore-graph-empty";
      error.textContent = message;
      element.replaceChildren(style, error);
    });
  const resume = () => {
    if (!document.hidden) void refreshLanguage();
  };
  document.addEventListener("visibilitychange", resume);
  window.addEventListener("daena:appearance", refreshLanguage);
  void refreshLanguage();
  window.addEventListener("daena:language", refreshLanguage);
  return () => {
    window.removeEventListener("daena:language", refreshLanguage);
    document.removeEventListener("visibilitychange", resume);
    window.removeEventListener("daena:appearance", refreshLanguage);
    cancelled = true;
    listeners.abort();
    graph?.destroy();
    graph = null;
    element.replaceChildren();
  };
}
