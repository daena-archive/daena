<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { enabledProfileType, type DefaultControls } from "./profileDefaults.ts";
import { groupProfilePresets, type LoadedProfilePreset } from "./profilePresets.ts";

let {
  preferences,
  ondefault,
  presets,
  entityType,
  entityTypeOptions,
  manage = false,
  selected,
}: DefaultControls & {
  presets: LoadedProfilePreset[];
  entityType: string | null;
  entityTypeOptions: { id: string; label: string }[];
  manage?: boolean;
  selected?: string;
} = $props();

let chosenType = $state("");
let choice = $state("");
let busy = $state(false);
let error = $state("");
const type = $derived(
  enabledProfileType(chosenType || entityType, entityTypeOptions) || (manage ? entityTypeOptions[0]?.id : ""),
);
const label = $derived(
  entityTypeOptions.find((o) => o.id === type)?.label ??
    type
      ?.split(":")
      .at(-1)
      ?.replace(/^./, (c) => c.toUpperCase()),
);
const choices = $derived(groupProfilePresets(presets, type).suggested);
const saved = $derived(preferences.defaults[type]);
const current = $derived(choices.find((p) => p.id === saved));
const candidate = $derived(choices.find((p) => p.id === (choice || selected)) ?? current);

async function apply(id: string) {
  busy = true;
  error = "";
  try {
    await ondefault(type, id, presets);
    choice = "";
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy = false;
  }
}
</script>

{#if type}
  <details class="preference">
    <summary>{$ui("Project default")}</summary>
    <div class="row">
      {#if manage && entityTypeOptions.length}
        <select
          aria-label={$ui("Default entity type")}
          value={type}
          disabled={busy}
          onchange={(event) => {
            chosenType = event.currentTarget.value;
            choice = "";
            error = "";
          }}>
          {#each entityTypeOptions as option}
            <option value={option.id}>{option.label}</option>
          {/each}
        </select>
      {/if}
      <span role="status">{label} · {current?.document.name ?? $ui("Automatic suggestions")}</span>
    </div>
    {#if preferences.error}
      <span role="alert">{$ui("Couldn’t load defaults. {0} Reopen to retry.", preferences.error)}</span>
    {:else}
      {#if saved && !current}
        <span
          >{$ui(
            "The saved preset is hidden, missing or no longer suggested for {0}. Automatic suggestions apply until it returns or you change the default.",
            label,
          )}</span>
      {/if}
      <div class="row">
        {#if choices.length}
          <select
            aria-label={$ui("Default preset for {0}", label)}
            disabled={busy}
            value={candidate?.id ?? ""}
            onchange={(event) => (choice = event.currentTarget.value)}>
            <option value="" disabled>{$ui("Choose a preset")}</option>
            {#each choices as preset (preset.id)}
              <option value={preset.id}>{preset.document.name}</option>
            {/each}
          </select>
          <button
            type="button"
            disabled={busy || !candidate || candidate.id === saved}
            onclick={() => candidate && apply(candidate.id)}>{$ui("Use by default for {0}", label)}</button>
        {/if}
        {#if saved}
          <button type="button" disabled={busy} onclick={() => apply("")}>{$ui("Clear default")}</button>
        {/if}
      </div>
      {#if error}<span role="alert">{error}</span>{/if}
      <small>{$ui("Applies to future setups in this project. Open drafts stay unchanged.")}</small>
    {/if}
  </details>
{/if}

<style>
summary {
  cursor: pointer;
  font: var(--type-control);
  color: var(--link-ink);
}
.preference[open] summary {
  margin-bottom: 10px;
}
.preference {
  flex-shrink: 0;
  display: block;
  gap: 7px;
  min-width: 0;
  background: var(--surface-muted);
  color: var(--ink-soft);
  padding: 10px 12px;
  border-radius: 9px;
  font-size: 12px;
  overflow-wrap: anywhere;
}
.row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  min-width: 0;
}
button,
select {
  --control-min-height: 30px;
  min-width: 0;
  max-width: 100%;
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  min-height: var(--control-min-height);
  color: var(--ink);
  font: inherit;
  padding: 4px 8px;
}
select {
  flex: 1 1 130px;
}
button {
  cursor: pointer;
  font-weight: 600;
}
button:disabled {
  opacity: 0.55;
  cursor: default;
}
small {
  font-size: 11px;
}
</style>
