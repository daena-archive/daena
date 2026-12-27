<script lang="ts">
import { ArrowRight, Layers, Map } from "@lucide/svelte";
import { ui } from "$lib/i18n/ui";

let {
  menu = false,
  unavailable,
  onChoose,
}: {
  menu?: boolean;
  unavailable: string;
  onChoose: (provider: "canvas" | "physical") => void;
} = $props();

const id = $props.id();
let focusedHelp = $state<string | null>(null);
const choices = $derived([
  {
    provider: "canvas",
    icon: Layers,
    title: $ui("New canvas"),
    help: $ui("Help for New canvas"),
    description: $ui("Draw maps, import images or editable GeoJSON, or place existing maps together on a canvas."),
  },
  {
    provider: "physical",
    icon: Map,
    title: $ui("Generate physical world"),
    help: $ui("Help for Generate physical world"),
    description: $ui("Generate continents, oceans, climate and hazards. Copy parts of the base world to an editable layer to change them."),
  },
] as const);
</script>

<div class:menu class:choices={!menu} role={menu ? "menu" : "group"} aria-label={$ui("Create map")}>
  {#if unavailable}<p id={`${id}-reason`} role="status">{unavailable}</p>{/if}
  {#each choices as choice}
    {@const Icon = choice.icon}
    {@const helpId = `${id}-${choice.provider}`}
    {@const description = unavailable ? `${helpId} ${id}-reason` : helpId}
    <div class="map-provider-row">
      <button
        type="button"
        data-map-create={choice.provider}
        role={menu ? "menuitem" : undefined}
        aria-labelledby={`${helpId}-title`}
        aria-describedby={description}
        disabled={!!unavailable}
        onclick={() => onChoose(choice.provider)}>
        {#if !menu}<Icon size={26} strokeWidth={1.7} aria-hidden="true" />{/if}
        <span>
          <strong id={`${helpId}-title`}>{choice.title}</strong>
          {#if !menu}<span id={helpId}>{choice.description}</span>{/if}
        </span>
        {#if !menu && !unavailable}<ArrowRight size={20} strokeWidth={1.7} aria-hidden="true" />{/if}
      </button>
      {#if menu}
        <span class="map-help-wrapper">
          <button
            type="button"
            class="map-help"
            aria-label={choice.help}
            aria-describedby={helpId}
            onclick={(event) => event.currentTarget.focus()}
            onfocus={() => (focusedHelp = helpId)}
            onblur={() => (focusedHelp = null)}>?</button>
          <span id={helpId} class="map-help-tooltip" class:visible={focusedHelp === helpId} role="tooltip">
            {choice.description}
          </span>
        </span>
      {/if}
    </div>
  {/each}
</div>

<style>
button {
  display: grid;
  align-items: center;
  min-width: 0;
  min-height: var(--control-min-height);
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--link-ink);
  overflow-wrap: anywhere;
  cursor: pointer;
}
button:disabled {
  cursor: not-allowed;
  color: var(--unavailable-ink);
}
[data-map-create] {
  flex: 1;
  text-align: start;
}
.map-provider-row {
  display: flex;
  align-items: center;
}
button:enabled:hover {
  background: var(--selection-bg);
}
strong {
  display: block;
  color: var(--ink);
  font: var(--type-row);
}
button:disabled strong {
  color: var(--unavailable-ink);
}
p {
  margin: 0;
  padding: 12px 8px;
  color: var(--ink);
  font: var(--type-row);
}
.choices {
  margin-top: 32px;
  border-top: 1px solid var(--line);
}
.choices .map-provider-row {
  border-bottom: 1px solid var(--line);
}
.choices button {
  grid-template-columns: 26px minmax(0, 1fr) 20px;
  gap: 24px;
  min-height: 132px;
  padding: 24px 8px 24px 0;
}
.choices strong {
  margin-bottom: 6px;
  font: var(--type-section);
  font-size: 1.375rem;
}
.choices button > span {
  max-width: 448px;
  color: var(--secondary-ink);
  font: var(--type-row);
  font-weight: 400;
  line-height: 1.55;
}
.menu [data-map-create] {
  border-radius: var(--control-radius);
  padding: 8px 10px;
}
.menu {
  position: relative;
}
.map-help {
  width: var(--control-min-height);
  border-radius: var(--control-radius);
  border: 1px solid var(--control-border);
  color: var(--secondary-ink);
  font: var(--type-row);
}
.map-help-tooltip {
  display: none;
  position: absolute;
  top: calc(100% + 12px);
  z-index: 3;
  right: 0;
  width: min(240px, 100%);
  padding: 10px 12px;
  border-radius: var(--control-radius);
  background: var(--ink);
  color: var(--surface);
  font: var(--type-control);
  box-shadow: var(--shadow-md);
  pointer-events: none;
}
.map-help-wrapper:hover .map-help-tooltip,
.menu:not(:has(.map-help-wrapper:hover)) .map-help-tooltip.visible {
  display: block;
}
@container workbench (max-width: 560px) {
  .choices button {
    gap: 12px;
    padding-block: 20px;
  }
  .choices strong {
    font-size: 1.125rem;
  }
}
</style>
