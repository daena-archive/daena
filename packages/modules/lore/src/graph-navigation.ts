import type { Core, NodeSingular } from "cytoscape";

export function bindGraphNavigation(
  canvas: HTMLElement,
  graph: Core,
  mac: boolean,
  signal: AbortSignal,
  inspect: (node: NodeSingular) => void,
  open: (entityId: string) => void,
) {
  graph.on("tap", "node", (event) => {
    const node: NodeSingular = event.target;
    if (node.hasClass("type-hidden")) return;
    const click = event.originalEvent as MouseEvent | undefined;
    if (click?.button === 0 && (mac ? click.metaKey : click.ctrlKey)) open(node.id());
    else inspect(node);
  });

  // Cytoscape doesn't emit tap for the middle button. Compare in rendered
  // coordinates so zoom and pan affect this hit test just like a primary tap.
  function hit(event: MouseEvent) {
    const rect = canvas.getBoundingClientRect();
    const x = event.clientX - rect.left;
    const y = event.clientY - rect.top;
    const zoom = graph.zoom();
    const nodes = graph.nodes().not(".type-hidden");
    for (let i = nodes.length - 1; i >= 0; i--) {
      const node = nodes[i];
      const center = node.renderedPosition();
      const halfWidth = node.renderedOuterWidth() / 2;
      const halfHeight = node.renderedOuterHeight() / 2;
      const insetX = halfWidth - Math.abs(x - center.x);
      const insetY = halfHeight - Math.abs(y - center.y);
      if (insetX < 0 || insetY < 0) continue;
      // Cytoscape's round-rectangle auto radius is a quarter of the shorter side, capped at 8 model pixels.
      const radius = Math.min(halfWidth / 2, halfHeight / 2, 8 * zoom);
      if (insetX >= radius || insetY >= radius || Math.hypot(radius - insetX, radius - insetY) <= radius)
        return node.id();
    }
  }
  let press: { id: string; x: number; y: number } | undefined;
  const cancel = () => {
    press = undefined;
  };
  const dragged = (event: MouseEvent) => press && Math.hypot(event.clientX - press.x, event.clientY - press.y) > 4;
  const options = { capture: true, signal };
  canvas.addEventListener(
    "mousedown",
    (event) => {
      cancel();
      if (event.button !== 1) return;
      const id = hit(event);
      if (!id) return;
      event.preventDefault();
      event.stopPropagation();
      press = { id, x: event.clientX, y: event.clientY };
    },
    options,
  );
  window.addEventListener("blur", cancel, options);
  window.addEventListener(
    "mousemove",
    (event) => {
      if (dragged(event)) cancel();
    },
    options,
  );
  window.addEventListener(
    "mouseup",
    (event) => {
      if (!press || event.button !== 1) return;
      const id = press.id;
      const clicked = !dragged(event) && canvas.contains(event.target as Node) && hit(event) === id;
      cancel();
      if (clicked) {
        event.preventDefault();
        open(id);
      }
    },
    options,
  );
}
