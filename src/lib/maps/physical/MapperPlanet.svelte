<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { tick } from "svelte";
import { ChevronDown, Orbit, Sun, Scaling, Waves } from "@lucide/svelte";
import { planetLabels } from "./mapper";
import {
  planetGroups,
  planetFields,
  planetReadouts,
  planetErrors,
  editPlanet,
  compact,
  type PlanetDraft,
  type PlanetKey,
} from "./mapper-planet";
import {
  planetaryFromPreset,
  markPlanetaryCustom,
  type PlanetaryConfiguration,
  type PlanetaryPreset,
} from "./planetary";

let {
  draft = $bindable(),
  original,
  busy,
}: {
  draft: PlanetDraft;
  original?: PlanetaryConfiguration;
  busy: boolean;
} = $props();
const id = $props.id();
const icons = { day: Orbit, star: Sun, size: Scaling, air: Waves };
const groups = (Object.keys(planetGroups) as (keyof typeof planetGroups)[]).map((key) => ({
  key,
  title: planetGroups[key],
  icon: icons[key],
  fields: planetFields.filter((field) => field.group === key),
}));
const errors = $derived(planetErrors(draft));
const readouts = $derived(planetReadouts(draft));
let root: HTMLDivElement;
let presetField: HTMLSelectElement;
let confirmButton = $state<HTMLButtonElement>();

function selectPreset(preset: PlanetaryPreset) {
  if (preset === "custom") {
    draft = { ...draft, values: markPlanetaryCustom(draft.values) };
  } else if (draft.values.preset === "custom" || draft.invalidYear) {
    draft = { ...draft, replacement: preset };
    void tick().then(() => confirmButton?.focus());
  } else {
    draft = { values: planetaryFromPreset(preset) };
  }
}

async function resolvePreset(replace: boolean) {
  draft =
    replace && draft.replacement
      ? { values: planetaryFromPreset(draft.replacement) }
      : { ...draft, replacement: undefined };
  await tick();
  presetField.focus();
}

function edit(key: PlanetKey, input: HTMLInputElement) {
  draft = editPlanet(draft, original, key, Number.isFinite(input.valueAsNumber) ? input.valueAsNumber : null);
}

export function focusError() {
  if (draft.replacement) return confirmButton?.focus();
  const input = root.querySelector<HTMLInputElement>('input[aria-invalid="true"]');
  const group = input?.closest("details");
  if (group) group.open = true;
  input?.focus();
}
</script>

<div class="planet-settings" bind:this={root}>
  <label class="preset"
    >{$ui("Planet preset")}
    <select
      bind:this={presetField}
      value={draft.replacement ?? draft.values.preset}
      disabled={busy || !!draft.replacement}
      onchange={(event) => selectPreset(event.currentTarget.value as PlanetaryPreset)}>
      {#each Object.entries(planetLabels) as [value, label]}
        <option {value}>{$ui(label)}</option>
      {/each}
    </select>
  </label>
  {#if draft.replacement}
    <div class="confirm" role="group" aria-label={$ui("Replace planet settings")}>
      <p>
        {$ui("Replace all planet settings with {0}? Custom values will be lost.", $ui(planetLabels[draft.replacement]))}
      </p>
      <button type="button" bind:this={confirmButton} onclick={() => resolvePreset(false)}>{$ui("Keep edits")}</button>
      <button type="button" onclick={() => resolvePreset(true)}>{$ui("Apply preset")}</button>
    </div>
  {/if}
  <dl class="readouts">
    <div>
      <dt>{$ui("Gravity")}</dt>
      <dd>{readouts.gravity}</dd>
    </div>
    <div>
      <dt>{$ui("Sunlight")}</dt>
      <dd>{readouts.sunlight}</dd>
    </div>
    <div>
      <dt>{$ui("Earth days/yr")}</dt>
      <dd>{readouts.year == null ? "—" : compact(readouts.year)}</dd>
    </div>
  </dl>
  <p class="hint">{$ui("Sunlight is relative to Earth at the mean orbital distance.")}</p>
  <div class="groups">
    {#each groups as group}
      {@const Icon = group.icon}
      {@const problem = group.fields.find((f) => errors[f.key])}
      {@const errorLabel = problem?.label ?? (group.key === "day" && errors.year ? "Year length" : "")}
      <details
        ontoggle={(event) => {
          const group = event.currentTarget;
          if (group.open) group.scrollIntoView({ block: "nearest" });
        }}>
        <summary class:invalid={!!errorLabel}>
          <Icon size={18} aria-hidden="true" />
          <span
            >{$ui(group.title)}
            <small
              >{errorLabel ? $ui("Check {0}", $ui(errorLabel).toLowerCase()) : readouts.summaries[group.key]}</small>
          </span>
          <ChevronDown size={16} aria-hidden="true" />
        </summary>
        <fieldset disabled={busy || !!draft.replacement} aria-label={$ui(group.title)}>
          {#each group.fields as field}
            {@const error = errors[field.key]}
            <label>
              <span
                >{$ui(field.label)}
                {#if field.unit}<small>({field.unit})</small>{/if}</span>
              <input
                type="number"
                min={field.min}
                max={field.max}
                step={field.scale === 1 ? 1 : "any"}
                required
                value={draft.values[field.key] / field.scale}
                aria-invalid={!!error}
                aria-describedby={error ? id + field.key : undefined}
                oninput={(event) => edit(field.key, event.currentTarget)} />
              {#if error}<span class="error" id={id + field.key}>{error}</span>{/if}
            </label>
          {/each}
          {#if group.key === "day"}
            <label>
              <span>{$ui("Year length")} <small>({$ui("Earth days")})</small></span>
              <input
                type="number"
                step="any"
                required
                value={draft.invalidYear
                  ? (draft.invalidYear.days ?? "")
                  : (draft.enteredYear ?? (readouts.year == null ? "" : Number(readouts.year.toFixed(4))))}
                aria-invalid={!!errors.year}
                aria-describedby={errors.year ? id + "year-error" : id + "year"}
                oninput={(event) => edit("year", event.currentTarget)} />
              {#if errors.year}<span class="error" id={id + "year-error"}>{errors.year}</span>{/if}
            </label>
            <p class="hint" id={id + "year"}>
              {#if readouts.local != null}{$ui(
                  "About {0} local days per year. Setting the year adjusts orbital distance for this star’s mass.",
                  compact(readouts.local),
                )}{:else}{$ui("Setting the year adjusts orbital distance for this star’s mass.")}{/if}
            </p>
          {:else if group.key === "star"}
            <p class="hint">
              {$ui(
                "Distance and star mass set the year. Eccentricity runs from 0 for a circle to 0.6 for an elongated orbit.",
              )}
            </p>
          {:else if group.key === "size"}
            <p class="hint">{$ui("Surface gravity at this radius and density is {0}.", readouts.gravity)}</p>
          {:else}
            <p class="hint">
              {$ui(
                "Reflectivity is saved with the planet. The climate model currently calculates reflection from surface conditions.",
              )}
            </p>
          {/if}
        </fieldset>
      </details>
    {/each}
  </div>
</div>

<style>
.planet-settings,
.preset {
  display: grid;
  gap: 0.55rem;
  min-width: 0;
}
.preset,
fieldset label {
  font-size: 0.82rem;
  font-weight: 500;
}
input,
select,
.confirm button {
  --control-min-height: 34px;
  box-sizing: border-box;
  min-width: 0;
  width: 100%;
  padding: 0.48rem 0.55rem;
  font: inherit;
  color: inherit;
  background: var(--surface);
  border: 1px solid var(--control-border);
  border-radius: 0.4rem;
}
input {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
input:focus-visible,
select:focus-visible,
summary:focus-visible,
button:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: 2px;
}
.confirm {
  background: var(--selection-bg);
  padding: 0.7rem;
  border: 1px solid var(--control-border);
  border-radius: 0.45rem;
  font-size: 0.8rem;
  line-height: 1.45;
}
.confirm p {
  margin: 0 0 0.55rem;
}
.confirm button {
  width: auto;
  cursor: pointer;
}
.readouts {
  display: grid;
  grid-template-columns: 1fr 1fr 1.25fr;
  padding: 0.65rem 0;
  margin: 0.15rem 0 0;
  background: var(--surface-muted);
  border-radius: 0.45rem;
  font-variant-numeric: tabular-nums;
}
.readouts div {
  text-align: center;
  min-width: 0;
}
.readouts div + div {
  border-left: 1px solid var(--line);
}
dt,
.hint,
small {
  font-size: 0.72rem;
  color: var(--secondary-ink);
  font-weight: 400;
}
dd {
  margin: 0.25rem 0 0;
  font-weight: 600;
  font-size: 0.86rem;
  overflow-wrap: anywhere;
}
.hint {
  line-height: 1.45;
  margin: 0;
}
.groups {
  margin-top: 0.2rem;
}
details {
  border-top: 1px solid var(--line);
}
details:last-child {
  border-bottom: 1px solid var(--line);
}
summary {
  display: flex;
  align-items: center;
  gap: 0.7rem;
  padding: 0.75rem 0.1rem;
  cursor: pointer;
  list-style: none;
  font-size: 0.85rem;
  font-weight: 600;
}
summary::-webkit-details-marker {
  display: none;
}
summary small {
  display: block;
  margin-top: 0.18rem;
}
summary :global(svg) {
  flex: none;
  color: var(--link-ink);
}
summary :global(svg:last-child) {
  margin-left: auto;
  color: var(--secondary-ink);
}
details[open] summary :global(svg:last-child) {
  transform: rotate(180deg);
}
summary:hover {
  color: var(--link-ink);
}
fieldset {
  border: 0;
  margin: 0;
  padding: 0 0 0.85rem;
  min-width: 0;
  display: grid;
  gap: 0.6rem;
}
fieldset label {
  display: grid;
  grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr);
  align-items: center;
  gap: 0.32rem 0.5rem;
}
.error,
summary.invalid small {
  color: var(--danger);
}
.error {
  font-size: 0.76rem;
  grid-column: 1/-1;
}
input[aria-invalid="true"] {
  border-color: var(--danger);
}
</style>
