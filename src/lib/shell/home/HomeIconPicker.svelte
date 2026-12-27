<script lang="ts">
import { Minus } from "@lucide/svelte";
import { ui } from "$lib/i18n/ui";
import { CATALOG_ICON_OPTIONS, type CatalogIconId } from "$lib/entity-icons/catalog";

let { label, value = $bindable() }: { label: string; value?: CatalogIconId } = $props();
const choices: CatalogIconId[] = [
  "manuscript", "person", "place", "library", "reference", "anchor", "ship", "compass",
  "map", "mountain", "forest", "calendar", "journey", "scroll", "artifact", "faction",
  "crown", "castle", "star", "heart", "vision", "key", "collection", "object",
  "group", "language", "world", "concept", "encounter", "event", "era", "culture",
];
</script>

<fieldset>
  <legend>{label}</legend>
  <button type="button" title={$ui("Use default icon")} aria-label={$ui("Use default icon")}
    aria-pressed={!value} onclick={() => value = undefined}>
    <Minus size={17} aria-hidden="true" />
  </button>
  {#each choices as id}
    {@const option = CATALOG_ICON_OPTIONS.find((item) => item.id === id)!}
    {@const Icon = option.component}
    <button type="button" title={$ui(option.label)} aria-label={$ui(option.label)}
      aria-pressed={value === id} onclick={() => value = id}>
      <Icon size={17} aria-hidden="true" />
    </button>
  {/each}
</fieldset>

<style>
fieldset {
  margin: 22px 0 0;
  padding: 0;
  border: none;
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(max(40px, var(--control-min-height)), 1fr));
  gap: 6px;
}
legend { font-weight: 650; padding: 0 0 8px; }
button {
  display: grid;
  place-items: center;
  min-height: max(40px, var(--control-min-height));
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--secondary-ink);
  border: 1px solid var(--line-strong);
  cursor: pointer;
}
button:hover, button[aria-pressed="true"] {
  color: var(--link-ink);
  background: var(--selection-bg);
  border-color: currentColor;
}
button[aria-pressed="true"] { box-shadow: inset 0 0 0 1px currentColor; }
</style>
