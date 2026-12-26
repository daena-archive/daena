<script lang="ts">
import { PanelRight } from "@lucide/svelte";
import { ui } from "$lib/i18n/ui";

let {
  open,
  element = $bindable(null),
  onToggle,
}: {
  open: boolean;
  element?: HTMLButtonElement | null;
  onToggle: () => void;
} = $props();
</script>

<button
  bind:this={element}
  class="details-toggle"
  type="button"
  aria-pressed={open}
  title={open ? $ui("Hide details") : $ui("Show details")}
  onclick={(event) => {
    // WebKit doesn't focus a button on pointer activation.
    event.currentTarget.focus();
    onToggle();
  }}>
  <PanelRight size={16} strokeWidth={1.8} aria-hidden="true" />
  {$ui("Details")}
</button>

<style>
.details-toggle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: var(--control-min-height);
  padding: 4px 10px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--selection-bg);
  color: var(--link-ink);
  font: var(--type-control);
  font-weight: 600;
  cursor: pointer;
}
.details-toggle[aria-pressed="true"] {
  border-color: var(--action-bg);
  background: var(--action-bg);
  color: var(--action-ink);
}
.details-toggle:hover {
  box-shadow: inset 0 0 0 1px currentColor;
}
.details-toggle:active {
  box-shadow: inset 0 0 0 2px currentColor;
}
@media (forced-colors: active) {
  .details-toggle[aria-pressed="true"] {
    border-color: Highlight;
    border-style: double;
  }
}
</style>
