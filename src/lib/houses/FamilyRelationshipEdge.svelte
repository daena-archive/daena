<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { familyPath } from "./familyPath.ts";
import { BaseEdge, EdgeLabel, Position } from "@xyflow/svelte";
import { formatCalendarDate } from "$lib/date";
import type { ParentKind, PartnerKind } from "./model";
import { getTreeCanvasHost } from "./treeCanvasHost.ts";

let {
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  source,
  target,
  selected = false,
  data,
}: {
  id?: string;
  sourceX: number;
  sourceY: number;
  targetX: number;
  targetY: number;
  sourcePosition: Position;
  source: string;
  target: string;
  selected?: boolean;
  data?: {
    role: string;
    parentKind: ParentKind | null;
    partnerKind: PartnerKind | null;
    label: string;
    start: unknown;
    end: unknown;
    relationshipId?: string | null;
  };
} = $props();

const host = getTreeCanvasHost();

const partner = $derived(data?.role === "partner");
const relationshipId = $derived(data?.relationshipId ?? null);
const edgeTabIndex = $derived(relationshipId && selected ? 0 : relationshipId ? -1 : undefined);

function activateEdge(event: KeyboardEvent) {
  if (!relationshipId) return;
  if (event.key !== "Enter" && event.key !== " ") return;
  event.preventDefault();
  event.stopPropagation();
  host.onSelectRelationship(relationshipId);
}
const caption = $derived.by(() => {
  const label = data?.label?.trim() || (partner ? $ui("Partner") : $ui("Parent"));
  const start = data?.start ? formatCalendarDate(data.start) : "";
  const end = data?.end ? formatCalendarDate(data.end) : "";
  if (start && end && start !== "Undated" && end !== "Undated") return `${label} (${start} – ${end})`;
  if (start && start !== "Undated") return `${label} (${start})`;
  return label;
});
const shortLabel = $derived.by(() => {
  const raw = data?.label?.trim() || (partner ? $ui("Partner") : $ui("Parent"));
  return raw.length > 18 ? raw.slice(0, 18) + "…" : raw;
});
const dash = $derived.by(() => {
  switch (data?.parentKind) {
    case "adoptive":
      return "6 4";
    case "legal":
      return "2 3";
    case "guardian":
      return "8 3 2 3";
    case "step":
      return "1 4";
    default:
      return undefined;
  }
});
const sideways = $derived(sourcePosition === Position.Left || sourcePosition === Position.Right);
const markerKind = $derived.by(() => {
  if (partner) return "partner" as const;
  switch (data?.parentKind) {
    case "adoptive":
      return "adoptive" as const;
    case "legal":
      return "legal" as const;
    case "guardian":
      return "guardian" as const;
    case "step":
      return "step" as const;
    default:
      return null;
  }
});
// Separate the dashed run from a solid sibling or co-parent stroke.
const points = $derived(
  familyPath(
    [sourceX, sourceY],
    [targetX, targetY],
    sideways,
    host.cards,
    source,
    target,
    data?.role === "direct-parent" && dash ? -10 : 0,
  ),
);
const path = $derived("M " + points.map(([x, y]) => x + " " + y).join(" L "));
const middle = $derived(points.length / 2);
const labelX = $derived((points[middle - 1][0] + points[middle][0]) / 2);
const labelY = $derived((points[middle - 1][1] + points[middle][1]) / 2);
</script>

{#if partner}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <g
    class="family-edge family-edge-partner"
    class:selected
    data-relationship-id={relationshipId}
    tabindex={edgeTabIndex}
    role={relationshipId ? "button" : undefined}
    aria-label={caption}
    onkeydown={activateEdge}>
    <title>{caption}</title>
    <path d={path} class="partner-rail" fill="none" />
    <BaseEdge {id} {path} {labelX} {labelY} interactionWidth={20} />
    {#if selected}
      <EdgeLabel x={labelX} y={labelY}>
        <div class="edge-pill selected">{shortLabel}</div>
      </EdgeLabel>
    {/if}
  </g>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <g
    class="family-edge family-edge-parent"
    class:selected
    data-relationship-id={relationshipId}
    tabindex={edgeTabIndex}
    role={relationshipId ? "button" : undefined}
    aria-label={caption}
    onkeydown={activateEdge}>
    <title>{caption}</title>
    <!-- halo for contrast on light/warm backgrounds -->
    <path
      d={path}
      class="edge-halo"
      fill="none"
      stroke="var(--surface)"
      stroke-width="5.2"
      stroke-linecap="round"
      opacity="0.95"
      aria-hidden="true" />
    <BaseEdge
      {id}
      {path}
      {labelX}
      {labelY}
      interactionWidth={20}
      style={dash ? `stroke-dasharray:${dash}` : undefined} />
    {#if markerKind}
      <g transform="translate({labelX},{labelY})" aria-hidden="true" pointer-events="none">
        {#if markerKind === "adoptive"}
          <circle r="3.2" fill="var(--surface)" stroke="currentColor" stroke-width="1.2" />
        {:else if markerKind === "legal"}
          <rect
            x="-3.2"
            y="-3.2"
            width="6.4"
            height="6.4"
            rx="1"
            fill="var(--surface)"
            stroke="currentColor"
            stroke-width="1.2"
            transform="rotate(45)" />
        {:else if markerKind === "guardian"}
          <path d="M 0 -4 L 4 0 L 0 4 L -4 0 Z" fill="var(--surface)" stroke="currentColor" stroke-width="1.1" />
        {:else if markerKind === "step"}
          <circle r="1.8" fill="currentColor" />
        {/if}
      </g>
    {/if}
    {#if selected}
      <EdgeLabel x={labelX} y={labelY}>
        <div class="edge-pill selected">{shortLabel}</div>
      </EdgeLabel>
    {/if}
  </g>
{/if}

<style>
:global(.family-edge:focus),
:global(.family-edge:focus-visible) {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.edge-pill {
  position: absolute;
  padding: 2px 6px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft, var(--ink));
  font: 600 12px/1.25 var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  box-shadow: var(--shadow-sm, 0 1px 2px rgba(0, 0, 0, 0.06));
  pointer-events: none;
  white-space: nowrap;
}
.edge-pill.selected {
  border-color: var(--accent);
  color: var(--action-ink);
  background: var(--action-bg);
}
</style>
