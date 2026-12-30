<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { Handle, Position } from "@xyflow/svelte";
import { formatCalendarDate } from "$lib/date";
import { BRANCH_DIRECTIONS, type BranchDirection, type FamilyPerson, type HiddenCounts } from "./model.ts";
import { getTreeCanvasHost } from "./treeCanvasHost.ts";

let {
  data,
  selected = false,
}: {
  selected?: boolean;
  data: {
    person?: FamilyPerson;
    isRoot: boolean;
    hidden?: HiddenCounts;
    expanded?: Record<BranchDirection, boolean>;
    houses?: string[];
    roleBadge?: string | null;
    dimmed?: boolean;
    reducedDetail?: boolean;
    tabIndex?: number;
  };
} = $props();

const host = getTreeCanvasHost();
const person = $derived(data.person);
const showSecondary = $derived(!data.reducedDetail);
const cardTabIndex = $derived(data.tabIndex ?? 0);

function countLabel(count: number, truncated: boolean, lowerBound = 0) {
  if (!truncated) return String(count);
  if (count === 0) return "0";
  if (lowerBound > 0) return `${Math.max(count, lowerBound)}+`;
  return "99+";
}

function lifeSpan(value: FamilyPerson | undefined) {
  if (!value) return null;
  const birth = value.birth ? formatCalendarDate(value.birth) : "";
  const death = value.death ? formatCalendarDate(value.death) : "";
  if (!birth && !death) return null;
  if (birth && death) return `${birth} – ${death}`;
  return birth || death;
}

function onCardKeydown(event: KeyboardEvent) {
  if (event.key !== "Enter" || !person) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.shiftKey) host.onMakeRoot(person.id);
  else host.onSelectPerson(person.id);
}

function toggle(event: MouseEvent, direction: BranchDirection) {
  if (!person) return;
  event.preventDefault();
  event.stopPropagation();
  host.onToggleBranch(person.id, direction);
}

const BRANCH_COPY: Record<BranchDirection, { singular: string; plural: string; units: string }> = {
  parents: { singular: "{0} parent", plural: "{0} parents", units: "parents" },
  children: { singular: "{0} child", plural: "{0} children", units: "children" },
  siblings: { singular: "{0} sibling", plural: "{0} siblings", units: "siblings" },
  partners: { singular: "{0} partner", plural: "{0} partners", units: "partners" },
};

function chipCount(direction: BranchDirection) {
  return data.hidden?.[direction] ?? 0;
}

function chipHiding(direction: BranchDirection) {
  return Boolean(data.expanded?.[direction]) && chipCount(direction) === 0;
}

function chipVisible(direction: BranchDirection) {
  return chipCount(direction) > 0 || Boolean(data.expanded?.[direction]);
}

function chipText(direction: BranchDirection) {
  const { singular, plural, units } = BRANCH_COPY[direction];
  if (chipHiding(direction)) return $ui("Hide {0}", $ui(units));
  const count = chipCount(direction);
  const n = countLabel(count, Boolean(data.hidden?.truncated), data.hidden?.lowerBound ?? 0);
  return $ui(count === 1 && n === "1" ? singular : plural, n);
}

function chipAria(direction: BranchDirection) {
  return chipHiding(direction) ? chipText(direction) : $ui("Show {0}", chipText(direction));
}

const branchTabIndex = $derived(cardTabIndex === 0 ? 0 : -1);
const hasBranchChips = $derived(Boolean(data.hidden) && BRANCH_DIRECTIONS.some((direction) => chipVisible(direction)));
const cardAriaLabel = $derived.by(() => {
  if (!person) return "";
  const hasBranches =
    Boolean(data.hidden) &&
    ((data.hidden?.parents ?? 0) > 0 ||
      (data.hidden?.children ?? 0) > 0 ||
      (data.hidden?.siblings ?? 0) > 0 ||
      (data.hidden?.partners ?? 0) > 0 ||
      Boolean(data.expanded?.parents) ||
      Boolean(data.expanded?.children) ||
      Boolean(data.expanded?.siblings) ||
      Boolean(data.expanded?.partners));
  const description = [person.name, lifeSpan(person), person.secondaryLabel, ...(data.houses ?? []), data.roleBadge]
    .filter(Boolean)
    .join(" · ");
  return hasBranches ? $ui("{0}. Tab for branch controls", description) : description;
});
</script>

{#if person}
  <div
    class="card"
    title={cardAriaLabel}
    class:selected
    aria-pressed={selected}
    class:is-root={data.isRoot}
    class:is-dimmed={data.dimmed}
    data-person-id={person.id}
    tabindex={cardTabIndex}
    role="button"
    aria-label={cardAriaLabel}
    aria-roledescription={$ui("person")}
    aria-current={data.isRoot ? "true" : undefined}
    onkeydown={onCardKeydown}>
    <Handle id="north" type="target" position={Position.Top} isConnectable={false} />
    <Handle id="west" type="source" position={Position.Left} isConnectable={false} />
    <Handle id="east" type="source" position={Position.Right} isConnectable={false} />
    <div class="avatar-wrap">
      {#if host.avatar}
        {@render host.avatar(person.id, person.name)}
      {/if}
      {#if data.isRoot}<em class="root-badge">{$ui("Root")}</em>{/if}
    </div>
    <div class="copy">
      <strong>{person.name}</strong>
      {#if data.roleBadge}<em class="role-badge">{data.roleBadge}</em>{/if}
      {#if showSecondary && (lifeSpan(person) || person.secondaryLabel)}
        <span>{[lifeSpan(person), person.secondaryLabel].filter(Boolean).join(" · ")}</span>
      {/if}
      {#if data.houses?.length && !data.roleBadge}
        <span class="house">{data.houses[0]}{data.houses.length > 1 ? ` +${data.houses.length - 1}` : ""}</span>
      {/if}
    </div>
    <span class="card-description">{cardAriaLabel}</span>
    {#if hasBranchChips}
      <div
        class="branches"
        role="group"
        aria-label={$ui("Hidden relatives")}
        aria-roledescription={$ui("Branch controls")}>
        {#each BRANCH_DIRECTIONS as direction (direction)}
          {#if chipVisible(direction)}
            <button
              type="button"
              class="chip nodrag nopan"
              class:is-hide={chipHiding(direction)}
              tabindex={branchTabIndex}
              title={chipAria(direction)}
              aria-pressed={chipHiding(direction)}
              aria-label={chipAria(direction)}
              onclick={(event) => toggle(event, direction)}>
              {chipText(direction)}
            </button>
          {/if}
        {/each}
      </div>
    {/if}
    <Handle id="south" type="source" position={Position.Bottom} isConnectable={false} />
  </div>
{/if}

<style>
.card {
  position: relative;
  display: grid;
  grid-template-columns: 40px minmax(0, 1fr);
  gap: 0 10px;
  align-items: center;
  box-sizing: border-box;
  width: 100%;
  height: 100%;
  overflow: visible;
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: 5px;
  background: var(--surface);
  color: var(--ink);
  transition:
    border-color 140ms ease,
    box-shadow 140ms ease,
    transform 140ms ease;
}
.card:hover {
  border-color: var(--control-border);
}
.card:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 4px;
}
.card.is-root {
  border-color: var(--link-ink);
}
.card.is-dimmed {
  border-style: dashed;
  background: var(--canvas);
}
.card.is-dimmed .avatar-wrap {
  filter: grayscale(1);
}
.card.selected {
  box-shadow: inset 4px 0 var(--link-ink);
  background: var(--selection-bg);
}
.avatar-wrap {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  overflow: hidden;
  background: var(--surface-muted, #f0f1ee);
  border: 1px solid var(--line-soft, var(--line));
}
.avatar-wrap :global(img) {
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.copy {
  display: grid;
  gap: 1px;
  min-width: 0;
  align-content: center;
}
.copy strong,
.copy span,
.role-badge {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.copy strong {
  display: -webkit-box;
  white-space: normal;
  overflow-wrap: anywhere;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  font: 600 15px/1.2 var(--font-display, system-ui);
}
.card-description {
  display: none;
}
.card:focus-visible .card-description {
  position: absolute;
  z-index: 2;
  top: calc(100% + 7px);
  inset-inline: 0;
  display: block;
  padding: 8px;
  border: 1px solid var(--control-border);
  border-radius: 6px;
  color: var(--ink);
  background: var(--surface);
  overflow-wrap: anywhere;
  font:
    13px/1.4 system-ui,
    sans-serif;
}
.copy span {
  color: var(--secondary-ink);
  font:
    12px/1.25 system-ui,
    sans-serif;
}
.copy .house {
  color: var(--link-ink);
}
.role-badge {
  color: var(--ink);
  font:
    600 13px/1.25 system-ui,
    sans-serif;
}
.root-badge {
  position: absolute;
  left: 6px;
  bottom: 5px;
  color: var(--link-ink);
  font:
    600 12px/1.2 system-ui,
    sans-serif;
}
.branches {
  position: absolute;
  right: 6px;
  top: calc(100% + 3px);
  left: 6px;
  z-index: 2;
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  justify-content: flex-end;
  pointer-events: none;
}
.chip {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 26px;
  padding: 1px 6px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
  color: var(--ink-soft, var(--ink));
  font: 600 12px/1.2 var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
  pointer-events: auto;
  max-width: 100%;
  overflow-wrap: anywhere;
  cursor: pointer;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
}
.chip:hover {
  border-color: var(--line-strong);
  background: var(--surface-muted, var(--surface));
  color: var(--ink);
}
.chip.is-hide,
.chip[aria-pressed="true"] {
  background: var(--surface-muted, var(--surface));
  border-color: var(--line-strong);
  color: var(--ink);
}
.chip:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
:global(.svelte-flow__handle) {
  width: 8px;
  height: 8px;
  opacity: 0;
  border: none;
  background: transparent;
}
@media (prefers-reduced-motion: reduce) {
  .card {
    transition: none;
  }
}
</style>
