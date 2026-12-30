<script lang="ts">
import { ui } from "$lib/i18n/ui";
import ProfileAncestry from "./ProfileAncestry.svelte";
import { tick, untrack } from "svelte";
import { Check, Plus, Search } from "@lucide/svelte";
import { confirmDialog } from "$lib/dialogs.svelte";
import {
  allocatedAttributes,
  allocationSpent,
  componentHasValue,
  profileValidationErrors,
  type ProfileDocument,
  type ProfileComponent,
  type ProfileValue,
} from "./profile.ts";
import {
  capturePresetDefaults,
  defaultProfilePresetId,
  groupProfilePresets,
  hasDndAncestryField,
  matchingDndAncestry,
  profileForPresetSelection,
  type LoadedProfilePreset,
} from "./profilePresets.ts";
import ProfileDefaultPicker from "./ProfileDefaultPicker.svelte";
import { enabledProfileType, type DefaultControls } from "./profileDefaults.ts";
import ProfileFieldForm from "./ProfileFieldForm.svelte";
import ProfileValueEditor from "./ProfileValueEditor.svelte";

let {
  preferences,
  ondefault,
  presets,
  entityType,
  entityTypeOptions,
  entityName,
  busy,
  oncreate,
  oncancel,
  onmanage,
  onedit,
}: DefaultControls & {
  presets: LoadedProfilePreset[];
  entityType: string | null;
  entityTypeOptions: { id: string; label: string }[];
  entityName: string;
  busy: boolean;
  oncreate: (draft: ProfileDocument) => void;
  oncancel: () => void;
  onmanage: () => void;
  onedit: () => void;
} = $props();

let search = $state("");
let selected = $state(
  untrack(() =>
    defaultProfilePresetId(
      presets,
      entityType,
      preferences.defaults[enabledProfileType(entityType, entityTypeOptions)],
    ),
  ),
);
let defaults = $state.raw(untrack(() => profileForPresetSelection(presets, selected)));
let draft = $state.raw(untrack(() => defaults));
let adding = $state(false);
let panel: HTMLElement;
let editor = $state<ProfileValueEditor>();
let undo = $state.raw<Map<string, ProfileValue> | null>(null);
const errors = $derived(profileValidationErrors(draft));
const dirty = $derived(adding || errors.length > 0 || JSON.stringify(draft) !== JSON.stringify(defaults));
const selectedPreset = $derived(presets.find((p) => p.id === selected));
const filtered = $derived(
  presets.filter(({ document: p }) =>
    [p.name, p.genre, p.description, types(p.entityTypes)]
      .join(" ")
      .toLowerCase()
      .includes(search.trim().toLowerCase()),
  ),
);
const groups = $derived(groupProfilePresets(filtered, entityType));
const filled = $derived(draft.components.filter((c) => c.kind !== "derived" && componentHasValue(c)).length);
const pool = $derived(draft.allocation?.pool);
const spent = $derived(allocationSpent(draft));
const counted = $derived(allocatedAttributes(draft).filter((c) => !c.hidden));
const ancestry = $derived(hasDndAncestryField(draft) && matchingDndAncestry(draft));

function types(ids?: string[]) {
  return ids?.length
    ? ids.map((id) => entityTypeOptions.find((o) => o.id === id)?.label ?? id.replace(/^daena\.lore:/, "")).join(", ")
    : $ui("Universal");
}
export function mayDiscard() {
  return (
    !dirty ||
    confirmDialog({
      title: $ui("Discard starting values?"),
      message: $ui("Your edits and added fields for {0} will be lost.", entityName),
      confirmLabel: $ui("Discard"),
      cancelLabel: $ui("Keep editing"),
      danger: true,
    })
  );
}

function edit(next: ProfileDocument) {
  draft = next;
  onedit();
}

function load(list: LoadedProfilePreset[], id: string) {
  selected = id;
  defaults = profileForPresetSelection(list, id);
  edit(defaults);
  undo = null;
  adding = false;
  panel.scrollTop = 0;
}

// A manager refresh may update the library, never an in-progress copy.
export async function usePreset(list: LoadedProfilePreset[], id: string) {
  if (!list.some((p) => p.id === id) || !(await mayDiscard())) return false;
  search = "";
  load(list, id);
  return true;
}
export function refresh(list: LoadedProfilePreset[]) {
  if (!dirty && selected && list.some((p) => p.id === selected)) load(list, selected);
}

async function select(id: string) {
  if (busy || id === selected) return;
  if (dirty && !(await mayDiscard())) return;
  load(presets, id);
}

function redistribute() {
  const previous = undo;
  undo = previous ? null : new Map(counted.map((c) => [c.id, c.value]));
  const values = previous ?? new Map(counted.map((c) => [c.id, { type: "number", value: 0 } as ProfileValue]));
  edit({ ...draft, components: draft.components.map((c) => ({ ...c, value: values.get(c.id) ?? c.value })) });
}

async function startField() {
  adding = true;
  await tick();
  panel.querySelector<HTMLInputElement>("form input")?.focus();
}
async function add(field: ProfileComponent) {
  edit({ ...draft, components: [...draft.components, field] });
  adding = false;
  await tick();
  editor?.focusField(field.id);
}
</script>

{#snippet card(preset: LoadedProfilePreset)}
  {@const p = preset.document}
  <button class="preset-card" type="button" aria-pressed={selected === preset.id} onclick={() => select(preset.id)}>
    <strong
      >{p.name}{#if selected === preset.id}<Check size={15} aria-hidden="true" />{/if}</strong>
    <span
      >{$ui(
        p.components.length === 1 ? "{0} · {1} field" : "{0} · {1} fields",
        types(p.entityTypes),
        p.components.length,
      )}{#if p.allocation}
        {$ui(" · {0} pts", p.allocation.pool)}{/if}</span>
    {#if p.description}<span>{p.description}</span>{/if}
  </button>
{/snippet}

<div class="setup" inert={busy}>
  <aside aria-label={$ui("Starting point")}>
    <label class="search"
      ><Search size={14} aria-hidden="true" /><input
        type="search"
        aria-label={$ui("Search presets")}
        placeholder={$ui("Search presets")}
        bind:value={search} /></label>
    <button type="button" class="blank" aria-pressed={selected === ""} onclick={() => select("")}
      ><Plus size={14} />{$ui("Start blank")}</button>
    {#if groups.suggested.length}
      <h3>{$ui("Suggested")}</h3>
      {#each groups.suggested as p (p.id)}{@render card(p)}{/each}
    {/if}
    {#if groups.others.length}
      <h3>{$ui("All presets")}</h3>
      {#each groups.others as group}
        {#if group.genre}<h4>{group.genre}</h4>{/if}
        {#each group.presets as p (p.id)}{@render card(p)}{/each}
      {/each}
    {/if}
    {#if !filtered.length}<p>{$ui("No matching presets")}</p>{/if}
    <ProfileDefaultPicker {preferences} {ondefault} {presets} {entityType} {entityTypeOptions} {selected} />
  </aside>
  <section aria-label={$ui("Starting values")} bind:this={panel}>
    {#if selected === undefined}
      <h4>{$ui("Choose a starting point")}</h4>
      <p>{$ui("Select a preset to preview its fields and starting values, or start blank to define your own.")}</p>
    {:else}
      <div class="heading">
        <div>
          <h3>{$ui("Starting values")}</h3>
          <h4>{selectedPreset?.document.name ?? (selected ? $ui("Preset copy") : $ui("Blank Profile"))}</h4>
        </div>
        {#if !adding}<button type="button" onclick={startField}><Plus size={14} />{$ui("Add field")}</button>{/if}
      </div>
      {#if adding}
        <ProfileFieldForm fields={draft.components} onadd={add} oncancel={() => (adding = false)} />
      {:else if !draft.components.length}
        <p>{$ui("Add at least one field. You can leave its value unset.")}</p>
      {/if}
      {#if pool !== undefined}
        <div class="budget">
          <div class="heading">
            <strong aria-live="polite">{$ui("{0} of {1} assigned", spent, pool)}</strong>
            {#if undo || (counted.length && counted.every((c) => c.min <= 0 && c.max >= 0))}
              <button type="button" onclick={redistribute}
                >{undo ? $ui("Undo redistribution") : $ui("Distribute from zero")}</button>
            {/if}
          </div>
          <progress aria-label={$ui("Assigned points")} max={pool || 1} value={Math.max(0, Math.min(spent, pool))}
          ></progress>
          {#if spent === pool}{$ui("Lower another attribute to free points.")}{:else if spent > pool}{$ui(
              "{0} over the suggested budget. You can still create this Profile.",
              spent - pool,
            )}{:else}{$ui("{0} points available.", pool - spent)}{/if}
        </div>
      {/if}
      {#if hasDndAncestryField(draft)}
        <ProfileAncestry profile={draft} onchange={edit} />
      {/if}
      {#key selected}
        <ProfileValueEditor
          bind:this={editor}
          profile={draft}
          omitField={ancestry ? "tag-species" : undefined}
          {defaults}
          onchange={edit}
          onremove={(id) => edit({ ...draft, components: draft.components.filter((c) => c.id !== id) })} />
      {/key}
    {/if}
  </section>
</div>
{#if errors.length}<p class="error" role="alert">{errors[0]}</p>{/if}
<footer class="dialog-footer">
  <button type="button" disabled={busy} onclick={onmanage}>{$ui("Presets")}</button>
  <span
    >{$ui(
      draft.components.length === 1 ? "{0} · {1} field · {2} set" : "{0} · {1} fields · {2} set",
      entityName,
      draft.components.length,
      filled,
    )}</span>
  <button type="button" disabled={busy} onclick={oncancel}>{$ui("Cancel")}</button>
  <button
    class="primary-button"
    type="button"
    disabled={busy || adding || !draft.components.length || !!errors.length}
    onclick={() => oncreate(capturePresetDefaults(draft, defaults))}
    >{busy ? $ui("Creating…") : $ui("Create Profile")}</button>
</footer>

<style>
.setup,
footer {
  font-size: 12px;
  color: var(--ink);
  border-top: 1px solid var(--line);
}
.setup {
  display: grid;
  grid-template-columns: 240px minmax(0, 1fr);
  min-height: 0;
  height: min(58vh, 570px);
  overflow: hidden;
}
aside,
section {
  min-width: 0;
  overflow: auto;
  overscroll-behavior: contain;
}
aside {
  padding: 12px;
  background: var(--canvas);
  border-right: 1px solid var(--line);
}
section {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
section > * {
  flex-shrink: 0;
}
button,
.search {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 32px;
  background: var(--surface);
  border: 1px solid var(--line-strong);
  border-radius: 7px;
  font: inherit;
  color: var(--ink);
  padding: 0 10px;
}
button {
  cursor: pointer;
  font-weight: 600;
}
button:hover {
  background: var(--surface-muted);
}
:focus-visible,
.search:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
.search {
  color: var(--ink-soft);
}
input {
  min-width: 0;
  width: 100%;
  background: transparent;
  border: 0;
  color: var(--ink);
  outline: none;
  font: inherit;
}
.blank,
.preset-card {
  width: 100%;
  margin-top: 7px;
}
.preset-card {
  flex-direction: column;
  gap: 3px;
  text-align: left;
  align-items: stretch;
  overflow-wrap: anywhere;
  padding: 9px 11px;
  border-color: var(--line);
  font-weight: 400;
}
.preset-card strong,
.heading,
footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.preset-card strong {
  font-size: 13px;
}
.preset-card span,
footer span {
  font-size: 11px;
  color: var(--ink-soft);
  line-height: 1.4;
}
button[aria-pressed="true"] {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 8%, var(--surface));
  color: var(--accent-dark);
}
h3 {
  font-size: 10px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--ink-soft);
  margin: 0;
}
aside h3 {
  margin: 17px 0 8px 3px;
}
h4 {
  margin: 4px 0 0;
  font-size: 16px;
  overflow-wrap: anywhere;
}
aside h4 {
  font-size: 11px;
  margin: 12px 0 0 4px;
  color: var(--ink-soft);
}
.heading,
footer {
  flex-wrap: wrap;
}
.budget {
  background: var(--surface-muted);
  border-radius: 9px;
  padding: 10px 12px;
  color: var(--ink-soft);
}
.budget strong {
  color: var(--ink);
}
progress {
  display: block;
  width: 100%;
  height: 6px;
  margin: 8px 0;
  accent-color: var(--accent);
}
footer {
  padding: 12px 20px;
  flex-shrink: 0;
}
footer span {
  flex: 1;
  overflow-wrap: anywhere;
}
.primary-button {
  color: var(--on-accent);
  background: var(--accent-dark);
  border-color: transparent;
}
.primary-button:hover {
  background: var(--accent);
}
button:disabled {
  cursor: default;
  opacity: 0.5;
}
.error {
  margin: 0;
  padding: 8px 20px;
  color: var(--danger);
  font-size: 12px;
}
@media (max-width: 680px) {
  .setup {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 30%) minmax(0, 1fr);
  }
  aside {
    border: 0;
    border-bottom: 1px solid var(--line);
  }
  section,
  footer {
    padding: 10px 12px;
  }
  footer span {
    order: -1;
    flex-basis: 100%;
  }
}
</style>
