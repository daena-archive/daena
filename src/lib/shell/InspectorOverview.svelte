<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import type { Snippet } from "svelte";
import type { EntityFieldsTab, EntityFieldsTabId } from "./entityFields";

let {
  typeLabel,
  entityName,
  chips = [],
  aiEnabled = false,
  aiBusy = false,
  onFillAi,
  onOpenTab,
  notice,
  details,
}: {
  typeLabel: string;
  entityName: string;
  chips?: EntityFieldsTab[];
  aiEnabled?: boolean;
  aiBusy?: boolean;
  onFillAi?: () => void;
  onOpenTab: (tab?: EntityFieldsTabId) => void;
  notice?: Snippet;
  details?: Snippet;
} = $props();
</script>

<div class="inspector-heading">
  <div>
    <h2>{$messages.inspector.title}</h2>
    <p class="entity-name">{entityName} · {typeLabel}</p>
  </div>
  {#if aiEnabled && onFillAi}
    <div class="heading-actions">
      <button class="ai-action" type="button" onclick={onFillAi} disabled={aiBusy}
        >{aiBusy
          ? $messages.inspector.finding
          : $messages.inspector.fillWithAi}</button>
    </div>
  {/if}
</div>

{#if notice}
  {@render notice()}
{/if}

{#if details}
  {@render details()}
{/if}

<div class="overview-more">
  {#if chips.length}
    <div class="chips" role="group" aria-label={$messages.inspector.moreFields}>
      {#each chips as chip (chip.id)}
        <button
          type="button"
          class="chip"
          onclick={(event) => {
            event.currentTarget.focus();
            onOpenTab(chip.id);
          }}>
          <span>{chip.label}</span>
          {#if chip.count !== undefined && chip.count > 0}<em>{chip.count}</em>{/if}
        </button>
      {/each}
    </div>
  {/if}

  <button
    class="edit-fields quiet-button"
    type="button"
    onclick={(event) => {
      event.currentTarget.focus();
      onOpenTab();
    }}>{chips[0]?.id === "assets" ? $ui("Manage attachments") : $ui("More details")}</button>
</div>

<style>
.inspector-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
  padding: 18px 17px 12px;
  border-bottom: 1px solid var(--line);
}
.inspector-heading h2 {
  margin: 0;
  font: var(--type-section);
}
.entity-name {
  margin: 4px 0 0;
  color: var(--secondary-ink);
  font: var(--type-secondary);
  overflow-wrap: anywhere;
}
.heading-actions {
  max-width: 100%;
}
.ai-action {
  min-height: var(--control-min-height);
  padding: 4px 8px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--link-ink);
  font: var(--type-control);
  cursor: pointer;
}
.ai-action:disabled {
  opacity: 0.65;
  cursor: wait;
}
.overview-more {
  container: details-links / inline-size;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
  padding: 10px 16px 16px;
}
.chips {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 2px 8px;
}
@container details-links (max-width: 270px) {
  .chips { grid-template-columns: 1fr; }
}
.chip {
  justify-content: space-between;
  text-align: start;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: var(--control-min-height);
  max-width: 100%;
  padding: 4px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--link-ink);
  cursor: pointer;
  font: var(--type-control);
  font-weight: 600;
  overflow-wrap: anywhere;
}
.chip:hover,
.ai-action:enabled:hover {
  background: var(--selection-bg);
  text-decoration: underline;
}
.chip em {
  min-width: 18px;
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--canvas);
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-variant-numeric: tabular-nums;
  text-align: center;
}
</style>
