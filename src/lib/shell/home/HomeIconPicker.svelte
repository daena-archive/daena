<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { CATALOG_ICON_OPTIONS, type CatalogIconId } from "$lib/entity-icons/catalog";

let { label, value = $bindable() }: { label: string; value?: CatalogIconId } = $props();
const groups: { label: string; icons: CatalogIconId[] }[] = [
  {
    label: "Writing",
    icons: ["manuscript", "library", "reference", "scroll", "collection", "language", "concept", "vision"],
  },
  {
    label: "People and places",
    icons: ["person", "group", "faction", "culture", "place", "castle", "forest", "mountain"],
  },
  { label: "Time and travel", icons: ["calendar", "event", "era", "journey", "encounter", "map", "compass", "world"] },
  { label: "Objects", icons: ["object", "artifact", "key", "anchor", "ship", "crown", "star", "heart"] },
];
</script>

<fieldset>
  <legend>{label}</legend>
  <button type="button" class="default" aria-pressed={!value} onclick={() => (value = undefined)}>
    {$ui("Use default")}
  </button>
  {#each groups as group}
    <div class="category">{$ui(group.label)}</div>
    <div class="choices">
      {#each group.icons as id}
        {@const option = CATALOG_ICON_OPTIONS.find((item) => item.id === id)!}
        {@const Icon = option.component}
        <button
          type="button"
          title={$ui(option.label)}
          aria-label={$ui(option.label)}
          aria-pressed={value === id}
          onclick={() => (value = id)}>
          <Icon size={17} aria-hidden="true" />
        </button>
      {/each}
    </div>
  {/each}
</fieldset>

<style>
fieldset {
  container: icons / inline-size;
  margin: 22px 0 0;
  padding: 0;
  border: none;
  min-width: 0;
}
.default {
  padding-inline: 12px;
}
.category {
  margin-block: 12px 6px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.choices {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 6px;
}
@container icons (min-width: 400px) {
  .choices {
    grid-template-columns: repeat(8, minmax(0, 1fr));
  }
}
legend {
  font-weight: 650;
  padding: 0 0 8px;
}
button {
  display: grid;
  place-items: center;
  min-height: var(--control-min-height);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--secondary-ink);
  border: 1px solid var(--line-strong);
  cursor: pointer;
}
button:hover,
button[aria-pressed="true"] {
  color: var(--link-ink);
  background: var(--selection-bg);
  border-color: currentColor;
}
button[aria-pressed="true"] {
  box-shadow: inset 0 0 0 1px currentColor;
}
</style>
