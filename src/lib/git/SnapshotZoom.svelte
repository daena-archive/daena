<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { Minus, Plus, Maximize } from "@lucide/svelte";

let { zoom = $bindable(), fit }: { zoom: number; fit: string } = $props();
</script>

<div role="group" aria-label={$ui("Zoom controls")}>
  <button class="quiet-button" disabled={zoom <= 1} onclick={() => (zoom /= 2)} aria-label={$ui("Zoom out")}
    ><Minus size={15} /></button>
  <button class="quiet-button" onclick={() => (zoom = 1)}><Maximize size={14} />{fit}</button>
  <button class="quiet-button" disabled={zoom >= 8} onclick={() => (zoom *= 2)} aria-label={$ui("Zoom in")}
    ><Plus size={15} /></button>
</div>

<style>
div {
  display: inline-flex;
  gap: 4px;
  align-items: center;
}
button[aria-label] {
  padding: 8px;
  min-width: var(--control-min-height, 34px);
}
</style>
