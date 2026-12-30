<script lang="ts" generics="T">
import { ArrowDown, ArrowUp, GripVertical } from "@lucide/svelte";
import { tick, type Snippet } from "svelte";
import { ui } from "$lib/i18n/ui";
import { move } from "./layout";

let {
  items,
  index,
  label,
  children,
  action,
}: {
  items: T[];
  index: number;
  label: string;
  children: Snippet;
  action: Snippet;
} = $props();

let row: HTMLDivElement;
async function reorder(to: number, button?: HTMLButtonElement) {
  move(items, index, to);
  await tick();
  (button ?? row.querySelector("button"))?.focus();
  row.scrollIntoView({ block: "nearest" });
}

function drop(event: DragEvent) {
  event.preventDefault();
  const from = event.dataTransfer?.getData("application/x-daena-home-row");
  if (from) void reorder(Number(from));
}
</script>

<div
  class="order-row"
  bind:this={row}
  role="group"
  aria-label={label}
  ondragover={(event) => event.preventDefault()}
  ondrop={drop}>
  <span
    draggable="true"
    aria-hidden="true"
    ondragstart={(event) => event.dataTransfer?.setData("application/x-daena-home-row", String(index))}>
    <GripVertical size={14} />
  </span>
  {@render children()}
  {#each [-1, 1] as step}
    {@const Arrow = step < 0 ? ArrowUp : ArrowDown}
    {@const blocked = step < 0 ? index === 0 : index === items.length - 1}
    <button
      type="button"
      aria-disabled={blocked}
      aria-label={step < 0 ? $ui("Move {0} up", label) : $ui("Move {0} down", label)}
      onclick={(event) => {
        if (!blocked) void reorder(index + step, event.currentTarget);
      }}>
      <Arrow size={15} aria-hidden="true" />
    </button>
  {/each}
  {@render action()}
</div>

<style>
.order-row {
  display: flex;
  align-items: center;
  border-bottom: 1px solid var(--line);
  min-height: 54px;
}
span,
button {
  display: grid;
  place-items: center;
  color: var(--secondary-ink);
}
span {
  cursor: grab;
  padding-right: 4px;
}
button {
  width: 28px;
  min-height: var(--control-min-height);
  border: 0;
  background: transparent;
  cursor: pointer;
}
button[aria-disabled="true"] {
  opacity: 0.4;
  cursor: default;
}
button[aria-disabled="false"]:hover {
  background: var(--selection-bg);
}
@media (pointer: coarse) {
  button {
    width: 44px;
  }
  span {
    display: none;
  }
}
</style>
