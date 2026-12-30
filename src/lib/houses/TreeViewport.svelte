<script lang="ts">
import { useStore, useSvelteFlow } from "@xyflow/svelte";
import { untrack } from "svelte";

let { selectedPersonId, clipped = $bindable(false) }: { selectedPersonId: string | null; clipped?: boolean } = $props();
const store = useStore();
const flow = useSvelteFlow();
let previous: { width: number; height: number } | undefined;

$effect(() => {
  const { width, height, viewport, nodes } = store;
  if (!width || !height || !nodes.length) return;
  const { x, y, zoom } = viewport;
  const bounds = flow.getNodesBounds(nodes);
  clipped =
    bounds.x * zoom + x < -1 ||
    bounds.y * zoom + y < -1 ||
    (bounds.x + bounds.width) * zoom + x > width + 1 ||
    (bounds.y + bounds.height) * zoom + y > height + 1;
});

// Flow retains the top-left corner on resize. Keep the same center and
// zoom instead, panning only as far as needed to keep the selection visible.
$effect(() => {
  const { width, height } = store;
  if (!width || !height) return;
  const before = previous;
  previous = { width, height };
  if (!before) return;
  untrack(() => {
    const viewport = flow.getViewport();
    const zoom = viewport.zoom;
    let x = viewport.x + (width - before.width) / 2;
    let y = viewport.y + (height - before.height) / 2;
    if (selectedPersonId && flow.getNode(selectedPersonId)) {
      const card = flow.getNodesBounds([selectedPersonId]);
      x = Math.max(8 - card.x * zoom, Math.min(x, width - 8 - (card.x + card.width) * zoom));
      y = Math.max(8 - card.y * zoom, Math.min(y, height - 8 - (card.y + card.height) * zoom));
    }
    void flow.setViewport({ x, y, zoom });
  });
});
</script>
