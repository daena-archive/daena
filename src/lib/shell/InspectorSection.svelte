<script lang="ts">
import type { Snippet } from "svelte";
import { ChevronRight } from "@lucide/svelte";

interface Props {
  title: string;
  count?: number;
  preview?: string;
  open?: boolean;
  nested?: boolean;
  /** Keep the author's expand/collapse choice instead of resetting when `open` changes. */
  sticky?: boolean;
  children: Snippet;
}

let { title, preview, count, open = true, nested = false, sticky = false, children }: Props = $props();
// svelte-ignore state_referenced_locally -- sticky groups keep this first `open` until remount
let expanded = $state(open);

$effect(() => {
  if (!sticky) expanded = open;
});
</script>

<details class="inspector-group" class:nested bind:open={expanded}>
  <summary>
    <ChevronRight size={14} strokeWidth={1.8} aria-hidden="true" />
    <div>
      <strong>{title}</strong>{#if preview && !expanded}<small>{preview}</small>{/if}
    </div>
    {#if count !== undefined && count > 0}<span>{count}</span>{/if}
  </summary>
  <div class="inspector-group-body">{@render children()}</div>
</details>

<style>
.inspector-group {
  border-bottom: 1px solid var(--line);
}
.inspector-group summary {
  display: grid;
  min-height: max(42px, var(--control-min-height));
  grid-template-columns: 16px minmax(0, 1fr) auto;
  align-items: center;
  gap: 7px;
  padding: 0 15px;
  color: var(--ink-soft);
  cursor: pointer;
  list-style: none;
}
.inspector-group summary::-webkit-details-marker {
  display: none;
}
.inspector-group summary:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
.inspector-group summary :global(svg) {
  transition: transform 0.16s ease;
}
.inspector-group[open] > summary :global(svg) {
  transform: rotate(90deg);
}
.inspector-group summary strong {
  font-size: 0.75rem;
  overflow-wrap: anywhere;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.inspector-group summary small {
  display: block;
  padding: 2px 0 6px;
  overflow-wrap: anywhere;
  font-size: 11px;
}
.inspector-group summary span {
  min-width: 20px;
  padding: 2px 6px;
  border-radius: 999px;
  background: var(--canvas);
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-variant-numeric: tabular-nums;
  text-align: center;
}
.inspector-group-body {
  padding: 2px 15px 17px;
}
.inspector-group.nested {
  border-bottom: 0;
  border-top: 1px solid var(--line);
}
.inspector-group.nested:first-child {
  border-top: 0;
}
.inspector-group.nested > summary {
  min-height: 36px;
  padding: 0;
}
.inspector-group.nested .inspector-group-body {
  padding: 0 0 12px;
}
</style>
