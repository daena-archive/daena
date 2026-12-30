<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { tick } from "svelte";
import { Minus, Plus, RotateCcw, Trash2 } from "@lucide/svelte";
import {
  componentHasValue,
  evaluateProfile,
  formatProfileValue,
  PROFILE_COMPONENT_KINDS,
  PROFILE_KIND_LABELS,
  type ProfileComponent,
  type ProfileDocument,
  type ProfileValue,
} from "./profile.ts";
import { valuesEqual } from "./profileHistory.ts";

// The owner decides when to commit the draft and which values "Restore" refers to.
let {
  profile,
  defaults,
  omitField,
  readonly = false,
  showHidden = false,
  onchange,
  onremove,
}: {
  profile: ProfileDocument;
  defaults?: ProfileDocument;
  omitField?: string;
  readonly?: boolean;
  showHidden?: boolean;
  onchange: (next: ProfileDocument) => void;
  onremove?: (id: string) => void;
} = $props();

let root: HTMLDivElement;
let search = $state("");
const searchable = $derived(profile.components.length > 12);
const query = $derived(searchable ? search.trim().toLowerCase() : "");
const byId = $derived(new Map(profile.components.map((c) => [c.id, c])));
function inputs(field: ProfileComponent) {
  if (field.override !== undefined) return $ui("Manual override");
  return field.dependencies
    ?.map((id) => {
      const name = byId.get(id)?.name ?? id;
      return evaluated.get(id) == null ? $ui("{0} (unset)", name) : name;
    })
    .join(", ");
}
const original = $derived(new Map(defaults?.components.map((c) => [c.id, c.value])));
const evaluated = $derived(evaluateProfile(profile));
const groups = $derived(
  PROFILE_COMPONENT_KINDS.map((kind) => {
    const fields = profile.components.filter(
      (c) => c.kind === kind && c.name.toLowerCase().includes(query) && c.id !== omitField && (showHidden || !c.hidden),
    );
    const filled = fields.filter((c) =>
      kind === "derived" ? evaluated.get(c.id) != null : componentHasValue(c),
    ).length;
    return { kind, fields, filled };
  }).filter((group) => group.fields.length),
);

export async function focusField(id: string) {
  if (query) {
    search = "";
    await tick();
  }
  const row = Array.from(root.querySelectorAll<HTMLElement>("[data-field]")).find((el) => el.dataset.field === id);
  const group = row?.closest("details");
  if (group) group.open = true;
  row?.querySelector<HTMLElement>("input,select")?.focus();
}

function change(id: string, value: ProfileValue) {
  onchange({
    ...profile,
    components: profile.components.map((field) => (field.id === id ? { ...field, value } : field)),
  });
}

function readNumber(input: HTMLInputElement) {
  if (input.validity.badInput) return NaN;
  return input.value === "" ? null : input.valueAsNumber;
}

function step(field: ProfileComponent, delta: number) {
  if (field.value.type !== "number") return;
  const next = (field.value.value || 0) + delta;
  change(field.id, { type: "number", value: Math.min(field.max ?? Infinity, Math.max(field.min ?? -Infinity, next)) });
}
</script>

<div class="values" bind:this={root}>
  {#if searchable}
    <input type="search" aria-label={$ui("Search fields")} placeholder={$ui("Search fields")} bind:value={search} />
    {#if query && !groups.length}<p>{$ui("No matching fields")}</p>{/if}
  {/if}
  {#each groups as group, index (group.kind)}
    <details open={!!query || index === 0 || group.kind === "derived"}>
      <summary>{$ui(PROFILE_KIND_LABELS[group.kind])} <small>{group.filled} / {group.fields.length}</small></summary>
      <div class="fields">
        {#each group.fields as field (field.id)}
          {@const value = field.value}
          {@const initial = original.get(field.id)}
          {@const unit = value.type === "resource" ? (value.unit ?? field.unit) : field.unit}
          <div class="field" data-field={field.id}>
            <div class="label">
              <span>{field.name}</span>
              {#if field.kind !== "derived" && !readonly}
                {#if field.min !== undefined || field.max !== undefined}
                  <small>{field.min ?? "−∞"} – {field.max ?? "∞"}</small>
                {/if}
                {#if unit}<small>{unit}</small>{/if}
                {#if initial && !valuesEqual(initial, value)}
                  <button
                    type="button"
                    aria-label={$ui("Restore {0}", field.name)}
                    title={$ui("Restore original value")}
                    onclick={() => change(field.id, initial)}><RotateCcw size={13} /></button>
                {:else if !initial && onremove}
                  <button type="button" aria-label={$ui("Remove {0}", field.name)} onclick={() => onremove?.(field.id)}
                    ><Trash2 size={13} /></button>
                {/if}
              {/if}
            </div>
            {#if field.kind === "derived" && inputs(field)}
              <small class="inputs"
                >{field.override === undefined ? $ui("Uses {0}", inputs(field)) : inputs(field)}</small>
            {/if}
            {#if field.kind === "derived" || readonly}
              <output aria-label={field.name}
                >{formatProfileValue(field, evaluated.get(field.id)) || $ui("Unset")}</output>
            {:else if value.type === "number"}
              <div class="step">
                <button type="button" aria-label={$ui("Decrease {0}", field.name)} onclick={() => step(field, -1)}
                  ><Minus size={14} /></button>
                <input
                  type="number"
                  step="any"
                  min={field.min}
                  max={field.max}
                  aria-label={field.name}
                  placeholder={$ui("Unset")}
                  value={value.value ?? ""}
                  oninput={(e) => change(field.id, { type: "number", value: readNumber(e.currentTarget) })} />
                <button type="button" aria-label={$ui("Increase {0}", field.name)} onclick={() => step(field, 1)}
                  ><Plus size={14} /></button>
              </div>
            {:else if value.type === "resource"}
              <div class="resource">
                {#each ["current", "max"] as part}
                  <input
                    type="number"
                    step="any"
                    aria-label={part === "current" ? $ui("{0} current", field.name) : $ui("{0} max", field.name)}
                    placeholder={part === "current" ? $ui("Current") : $ui("Max")}
                    value={(part === "current" ? value.current : value.max) ?? ""}
                    oninput={(e) => change(field.id, { ...value, [part]: readNumber(e.currentTarget) })} />
                  {#if part === "current"}<span>/</span>{/if}
                {/each}
              </div>
            {:else if value.type === "boolean"}
              <select
                aria-label={field.name}
                value={value.value === null ? "" : String(value.value)}
                onchange={(e) =>
                  change(field.id, {
                    type: "boolean",
                    value: e.currentTarget.value === "" ? null : e.currentTarget.value === "true",
                  })}>
                <option value="">{$ui("Unset")}</option><option value="true">{$ui("Yes")}</option><option value="false"
                  >{$ui("No")}</option>
              </select>
            {:else if value.type === "rank" || value.type === "enum"}
              <select
                aria-label={field.name}
                value={value.value ?? ""}
                onchange={(e) => change(field.id, { type: value.type, value: e.currentTarget.value || null })}>
                <option value="">{$ui("Unset")}</option>
                {#each field.scale ?? [] as option}<option value={option}>{option}</option>{/each}
              </select>
            {:else}
              <input
                type="text"
                aria-label={field.name}
                value={value.value ?? ""}
                oninput={(e) => change(field.id, { type: "text", value: e.currentTarget.value || null })} />
            {/if}
          </div>
        {/each}
      </div>
    </details>
  {/each}
</div>

<style>
.values {
  flex-shrink: 0;
}
input[type="search"] {
  width: 100%;
  margin-bottom: 10px;
}
.inputs {
  overflow-wrap: anywhere;
}
details {
  border-top: 1px solid var(--line);
}
summary {
  padding: 12px 0;
  font-weight: 650;
  cursor: pointer;
  color: var(--ink);
  font-size: 13px;
}
summary small {
  float: right;
  font-variant-numeric: tabular-nums;
}
.fields {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 145px), 1fr));
  gap: 12px 16px;
  padding-bottom: 16px;
}
.field {
  min-width: 0;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 4px;
}
.label,
.step,
.resource {
  display: flex;
  align-items: center;
  gap: 6px;
}
.label {
  min-height: 23px;
  flex-wrap: wrap;
  color: var(--ink);
  font-size: 12px;
  overflow-wrap: anywhere;
}
.label span {
  margin-right: auto;
}
small {
  color: var(--ink-soft);
  font-weight: 450;
  font-size: 11px;
}
button,
select,
input {
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  font-size: 13px;
}
input,
select {
  min-width: 0;
  width: 100%;
  padding: 0 8px;
  height: 34px;
  box-sizing: border-box;
}
input[type="number"] {
  text-align: center;
  font-variant-numeric: tabular-nums;
  appearance: textfield;
}
input::-webkit-inner-spin-button,
input::-webkit-outer-spin-button {
  -webkit-appearance: none;
}
input:invalid {
  border-color: var(--danger);
}
button {
  display: grid;
  place-items: center;
  cursor: pointer;
  flex: none;
  padding: 0;
}
button:hover {
  color: var(--accent);
  background: var(--surface-muted);
}
.label button {
  height: 22px;
  width: 22px;
  border: 0;
  color: var(--ink-soft);
}
.step {
  gap: 0;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  background: var(--canvas);
}
.step button {
  width: 32px;
  height: 32px;
  border: 0;
  background: transparent;
}
.step input {
  border: 0;
  border-radius: 0;
  height: 32px;
  padding: 0 2px;
  font-weight: 600;
}
.step:has(:invalid) {
  border-color: var(--danger);
}
output {
  font-size: 18px;
  color: var(--accent);
  font-weight: 600;
}
:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
</style>
