<script lang="ts">
import { ui } from "$lib/i18n/ui";
import type { Snippet } from "svelte";
import { ENTITY_ACTIONS } from "../entity-lifecycle/vocabulary.ts";

let { name, onEdit, children }: { name: string; onEdit?: () => void; children: Snippet } = $props();
let open = $state(false);
let trigger: HTMLButtonElement;
let root: HTMLDivElement;

function dismiss() {
  open = false;
  trigger.focus();
}

$effect(() => {
  if (!open) return;
  function outside(event: Event) {
    if (!root.contains(event.target as Node)) open = false;
  }
  function escape(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    dismiss();
  }
  // WebKit otherwise focuses the enclosing tabpanel before dispatching a button click.
  const keepFocus = (event: MouseEvent) => event.preventDefault();
  root.addEventListener("mousedown", keepFocus);
  root.addEventListener("keydown", escape);
  document.addEventListener("pointerdown", outside);
  document.addEventListener("focusin", outside);
  return () => {
    root.removeEventListener("mousedown", keepFocus);
    root.removeEventListener("keydown", escape);
    document.removeEventListener("pointerdown", outside);
    document.removeEventListener("focusin", outside);
  };
});
</script>

<div class="entry-actions" bind:this={root} role="group" aria-label={$ui("Entry actions")}>
  <button
    type="button"
    bind:this={trigger}
    aria-label={$ui("Actions for {0}", name)}
    title={$ui("Entry actions")}
    aria-expanded={open}
    onclick={() => {
      trigger.focus();
      open = !open;
    }}>•••</button>
  {#if open}
    <!-- Return focus before either command opens its dialog. -->
    <div class="commands" onclickcapture={dismiss}>
      {#if onEdit}<button type="button" onclick={onEdit}>{ENTITY_ACTIONS.editIdentity}</button>{/if}
      {@render children()}
    </div>
  {/if}
</div>

<style>
.entry-actions {
  position: relative;
}
.entry-actions :global(button) {
  min-width: var(--control-min-height);
  min-height: var(--control-min-height);
  border: 0;
  border-radius: var(--control-radius);
  padding: 7px 9px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
  font: var(--type-control);
}
.commands {
  position: absolute;
  inset: calc(100% + 4px) 0 auto auto;
  z-index: 10;
  display: grid;
  min-width: 150px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
.commands :global(button) {
  text-align: start;
}
.entry-actions :global(button:hover),
.entry-actions :global(button:focus-visible),
.entry-actions button[aria-expanded="true"] {
  background: var(--surface-muted);
  color: var(--ink);
}
</style>
