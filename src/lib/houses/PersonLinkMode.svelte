<script lang="ts">
import { ui } from "$lib/i18n/ui";
let { mode = $bindable(), disabled }: { mode: "link" | "create"; disabled: boolean } = $props();
</script>

<div role="group" aria-label={$ui("Person")}>
  <button type="button" {disabled} aria-pressed={mode === "link"} onclick={() => (mode = "link")}
    >{$ui("Link existing")}</button>
  <button type="button" {disabled} aria-pressed={mode === "create"} onclick={() => (mode = "create")}
    >{$ui("Create person")}</button>
</div>

<style>
div {
  display: grid;
  grid-template-columns: 1fr 1fr;
  background: var(--surface-muted);
  border: 1px solid var(--control-border);
  border-radius: 8px;
  padding: 3px;
}
button {
  min-height: var(--control-min-height, 36px);
  cursor: pointer;
  background: transparent;
  color: var(--secondary-ink);
  border: 1px solid transparent;
  border-radius: var(--control-radius, 6px);
  font: var(--type-control);
}
button[aria-pressed="true"] {
  background: var(--selection-bg);
  border-color: var(--link-ink);
  color: var(--ink);
  font-weight: 700;
}
button:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
}
</style>
