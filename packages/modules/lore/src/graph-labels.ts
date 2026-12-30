import type { Core, NodeSingular } from "cytoscape";
import { mount, unmount } from "svelte";
import EntityIcon from "../../../../src/lib/entity-icons/EntityIcon.svelte";
import { DEFAULT_TYPE_COLOR, resolveEntityTypeColor } from "../../../../src/lib/entity-colors/presets.ts";
import type { EntityTypeDefinition } from "../../../plugin-sdk/src/generated.ts";

export function typeIcon(type: EntityTypeDefinition | undefined, pluginId: string, signal: AbortSignal) {
  const span = document.createElement("span");
  span.className = "graph-icon";
  const color = type?.iconColor ?? DEFAULT_TYPE_COLOR;
  span.style.setProperty("--day-icon", resolveEntityTypeColor(color, "light").fg);
  span.style.setProperty("--night-icon", resolveEntityTypeColor(color, "dark").fg);
  const icon = mount(EntityIcon, { target: span, props: { icon: type?.icon, pluginId, size: 16 } });
  signal.addEventListener("abort", () => void unmount(icon));
  return span;
}

// One transformed layer follows Cytoscape's model coordinates. Panning
// never measures labels or updates individual nodes.
export function graphLabels(
  canvas: HTMLElement,
  graph: Core,
  legend: Map<string, HTMLButtonElement>,
  select: (node: NodeSingular) => void,
  open: (id: string) => void,
  signal: AbortSignal,
) {
  const layer = document.createElement("div");
  layer.className = "graph-labels";
  canvas.append(layer);
  const labels = new Map<string, HTMLButtonElement>();
  const verbs = document.createElement("div");
  layer.append(verbs);
  function camera() {
    const { x, y } = graph.pan();
    layer.style.transform = `translate(${x}px,${y}px) scale(${graph.zoom()})`;
  }
  function place(node: NodeSingular) {
    const { x, y } = node.position();
    labels.get(node.id())!.style.transform = `translate(${x}px,${y}px) translate(-50%, -50%) scale(var(--name-scale))`;
  }
  for (const node of graph.nodes()) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "graph-person";
    button.style.width = node.data("width") + "px";
    const type = legend.get(node.data("typeLabel"));
    if (type) {
      const caption = document.createElement("small");
      for (const child of type.children) caption.append(child.cloneNode(true));
      button.append(caption);
    }
    const name = document.createElement("span");
    name.textContent = node.data("label");
    button.append(name);
    button.onfocus = () => {
      const { x, y } = node.renderedPosition();
      const dx = node.renderedOuterWidth() / 2;
      const dy = node.renderedOuterHeight() / 2;
      if (x < dx || y < dy || x + dx > graph.width() || y + dy > graph.height()) graph.center(node);
      select(node);
    };
    button.onclick = () => select(node);
    button.onkeydown = (event) => {
      if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
        event.preventDefault();
        open(node.id());
        return;
      }
      const step = { ArrowUp: -1, ArrowDown: 1, ArrowLeft: -1, ArrowRight: 1 }[event.key];
      if (!step || event.altKey || event.metaKey || event.ctrlKey) return;
      event.preventDefault();
      const visible = [...labels.values()].filter((el) => !el.hidden);
      visible[(visible.indexOf(button) + step + visible.length) % visible.length]?.focus({ preventScroll: true });
    };
    labels.set(node.id(), button);
    layer.append(button);
    place(node);
  }
  type Box = { x: number; y: number; halfWidth: number; halfHeight: number };
  function intersects(boxes: Box[], box: Box) {
    return boxes.some(
      (other) =>
        Math.abs(box.x - other.x) < box.halfWidth + other.halfWidth &&
        Math.abs(box.y - other.y) < box.halfHeight + other.halfHeight,
    );
  }

  function annotate() {
    verbs.replaceChildren();
    const active = graph.nodes(".hovered")[0] ?? graph.nodes(".selected")[0];
    const zoom = graph.zoom();
    const scale = Math.max(13 / 21, Math.min(1, zoom)) / zoom;
    const verbScale = Math.max(13 / 17, Math.min(1, zoom)) / zoom;
    const overview = zoom < 0.78;
    layer.classList.toggle("overview", overview);
    layer.style.setProperty("--name-scale", String(scale));
    layer.style.setProperty("--verb-scale", String(verbScale));

    // Reserve space for the selection and neighbours first. A crowded
    // marker stays in the keyboard order and reveals its name on focus.
    const visible = graph.nodes().not(".type-hidden");
    const priority = active?.closedNeighborhood("node").intersection(visible);
    const ordered = active && priority ? [active, ...priority.not(active), ...visible.difference(priority)] : visible;
    const occupied: Box[] = [];
    for (const node of ordered) {
      const button = labels.get(node.id())!;
      const box = {
        ...node.position(),
        halfWidth: (node.data("width") * scale) / 2,
        halfHeight: (overview ? 17 : 36) * scale,
      };
      const crowded = overview && node.id() !== active?.id() && intersects(occupied, box);
      button.classList.toggle("crowded", crowded);
      if (!crowded) occupied.push(box);
    }
    if (!active) return;
    for (const node of visible) {
      if (labels.get(node.id())!.classList.contains("crowded")) {
        occupied.push({ ...node.position(), halfWidth: 6 * scale, halfHeight: 6 * scale });
      }
    }
    for (const edge of active.connectedEdges().not(".type-hidden")) {
      const { x, y } = edge.midpoint();
      const verb = document.createElement("em");
      verb.textContent = edge.data("label");
      verb.style.left = x + "px";
      verb.style.top = y + "px";
      verbs.append(verb);
      const halfWidth = (verb.offsetWidth / 2 + 6) * verbScale;
      const halfHeight = (verb.offsetHeight / 2 + 4) * verbScale;
      const spot = [0, -1, 1, -2, 2]
        .map((i) => ({ x, y: y + i * halfHeight, halfWidth, halfHeight }))
        .find((box) => !intersects(occupied, box));
      if (!spot) verb.remove();
      else {
        verb.style.top = spot.y + "px";
        occupied.push(spot);
      }
    }
  }
  let frame = 0;
  const sync = () => {
    if (frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      let first = true;
      const selected = graph.nodes(".selected")[0];
      for (const node of graph.nodes()) {
        const button = labels.get(node.id())!;
        button.hidden = node.hasClass("type-hidden");
        button.tabIndex = (selected ? selected.id() === node.id() : first && !button.hidden) ? 0 : -1;
        if (!button.hidden) first = false;
        button.classList.toggle("faded", node.hasClass("faded"));
        button.setAttribute("aria-pressed", String(node.hasClass("selected")));
        place(node);
      }
      annotate();
    });
  };
  graph.on("pan zoom", camera);
  graph.on("class position zoom", sync);
  camera();
  sync();
  signal.addEventListener("abort", () => cancelAnimationFrame(frame));
}
