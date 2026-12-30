<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { tick, untrack } from "svelte";
import { confirmDialog } from "$lib/dialogs.svelte";
import {
  allocationSpent,
  cloneProfileData,
  evaluateProfile,
  formatProfileValue,
  formulaDependencies,
  newComponent,
  PROFILE_COMPONENT_KINDS,
  PROFILE_KIND_LABELS,
  profileHighlight,
  withDerivedDependencies,
  type ProfileComponent,
  type ProfileComponentKind,
  type ProfileDocument,
} from "./profile.ts";
import type { StoredProfileChange } from "./profileHistory.ts";
import { fieldReferences, definitionErrors } from "./profileDefinitions.ts";
import ProfileValueEditor from "./ProfileValueEditor.svelte";
import ProfileCard from "./ProfileCard.svelte";

let {
  document: doc,
  original,
  changes = [],
  initialField,
  onchange,
}: {
  document: ProfileDocument;
  original?: ProfileDocument;
  changes?: StoredProfileChange[];
  initialField?: string;
  onchange: (next: ProfileDocument) => void;
} = $props();
let selected = $state(untrack(() => initialField ?? doc.components[0]?.id ?? ""));
let query = $state("");
let kind = $state<ProfileComponentKind>("attribute");
let undo = $state.raw<{ doc: ProfileDocument; selected: string }[]>([]);
let formulaInput = $state<HTMLInputElement>();
let nameInput = $state<HTMLInputElement>();
const index = $derived(doc.components.findIndex((c) => c.id === selected));
const field = $derived(doc.components[index]);
const refs = $derived(fieldReferences(doc.components, changes, selected));
const locked = $derived(!!refs.entries.length || changes.some((c) => c.invalid));
const errors = $derived(definitionErrors(doc, original, changes));
const computed = $derived(evaluateProfile(doc));
const matches = $derived(doc.components.filter((c) => c.name.toLowerCase().includes(query.toLowerCase())));
const missing = $derived(
  (formulaDependencies(field?.formula) ?? [])
    .filter((id) => computed.get(id) == null)
    .map((id) => doc.components.find((c) => c.id === id)?.name ?? id),
);
function commit(next: ProfileDocument, id = selected) {
  undo = [...undo.slice(-49), { doc, selected }];
  selected = id;
  onchange(next);
}
function revert() {
  const last = undo.at(-1);
  if (!last) return;
  undo = undo.slice(0, -1);
  selected = last.selected;
  query = "";
  onchange(last.doc);
}
function patch(change: Partial<ProfileComponent>) {
  const next = withDerivedDependencies({ ...field, ...change });
  commit({ ...doc, components: doc.components.map((c) => (c.id === selected ? next : c)) });
}
async function changeKind(nextKind: ProfileComponentKind) {
  if (nextKind === field.kind || refs.protected) return;
  const id = field.id;
  if (
    !(await confirmDialog({
      title: $ui("Change field kind?"),
      message: $ui("This resets the field settings and default. You can undo it before saving."),
      confirmLabel: $ui("Change kind"),
    })) ||
    field?.id !== id
  )
    return;
  const next = newComponent(nextKind, field.name);
  if (nextKind === "proficiency") {
    next.value = { type: "rank", value: null };
    next.scale = ["Novice", "Expert"];
  }
  commit({ ...doc, components: doc.components.map((c) => (c.id === id ? { ...next, id, hidden: c.hidden } : c)) });
}
function move(offset: number) {
  const components = doc.components.slice();
  components.splice(index + offset, 0, ...components.splice(index, 1));
  commit({ ...doc, components });
}
async function add(duplicate = false) {
  const fresh = newComponent(duplicate ? field.kind : kind);
  if (fresh.kind === "proficiency") {
    fresh.value = { type: "rank", value: null };
    fresh.scale = ["Novice", "Expert"];
  }
  const next = duplicate ? { ...cloneProfileData(field), name: field.name + " copy", id: fresh.id } : fresh;
  if (duplicate && original) {
    next.value =
      field.value.type === "resource" ? { ...field.value, current: null, max: null } : { ...field.value, value: null };
    delete next.override;
    delete next.presetDefault;
    delete next.pin;
  }
  query = "";
  commit({ ...doc, components: [...doc.components, next] }, next.id);
  await tick();
  nameInput?.select();
}
function remove() {
  if (refs.protected) return;
  const components = doc.components.filter((c) => c.id !== selected);
  commit({ ...doc, components }, components[index]?.id ?? components.at(-1)?.id ?? "");
}
function numeric(el: HTMLInputElement) {
  return el.validity.badInput ? NaN : el.value === "" ? undefined : el.valueAsNumber;
}
function rank(i: number, value?: string, moveBy?: number) {
  const scale = field.scale?.slice() ?? [];
  if (moveBy) scale.splice(i + moveBy, 0, ...scale.splice(i, 1));
  else if (value === undefined) scale.splice(i, 1);
  else scale[i] = value;
  patch({ scale });
}
async function insertRef(id: string) {
  if (!id || !formulaInput) return;
  const text = field.formula ?? "";
  const start = formulaInput.selectionStart ?? text.length;
  const ref = "{" + id + "}";
  patch({ formula: text.slice(0, start) + ref + text.slice(formulaInput.selectionEnd ?? start) });
  await tick();
  formulaInput?.focus();
  formulaInput?.setSelectionRange(start + ref.length, start + ref.length);
}
</script>

<div class="tools">
  <label
    >{$ui("New field kind")}<select
      aria-label={$ui("New field kind")}
      value={kind}
      onchange={(e) => (kind = e.currentTarget.value as ProfileComponentKind)}>
      {#each PROFILE_COMPONENT_KINDS as k}<option value={k}
          >{$ui(k).replace(/^[a-z]/, (letter) => letter.toUpperCase())}</option
        >{/each}
    </select></label>
  <button type="button" onclick={() => add()}>{$ui("Add field")}</button>
  <button type="button" disabled={!undo.length} onclick={revert}>{$ui("Undo")}</button>
  <label
    >{$ui("Point pool")}<input
      type="number"
      min="0"
      step="any"
      aria-label={$ui("Point pool")}
      value={doc.allocation?.pool ?? ""}
      placeholder={$ui("Optional")}
      oninput={(e) => {
        const pool = numeric(e.currentTarget);
        commit({ ...doc, allocation: pool === undefined ? undefined : { pool } });
      }} /></label>
  <span>{$ui("{0} assigned", allocationSpent(doc))}</span>
</div>
<div class="definition">
  <aside>
    <input aria-label={$ui("Search fields")} type="search" placeholder={$ui("Search fields")} bind:value={query} />
    {#each PROFILE_COMPONENT_KINDS as k}
      {@const group = matches.filter((c) => c.kind === k)}
      {#if group.length}
        <h4>{$ui(PROFILE_KIND_LABELS[k])}</h4>
        {#each group as c (c.id)}
          <button type="button" aria-pressed={c.id === selected} onclick={() => (selected = c.id)}
            >{c.name || $ui("Unnamed")}{c.hidden ? $ui(" · Hidden") : ""}</button>
        {/each}
      {/if}
    {/each}
    {#if !matches.length}<p>{$ui("No fields")}</p>{/if}
  </aside>
  <section>
    {#if field}
      {@const ranked = field.value.type === "rank" || field.value.type === "enum"}
      {@const numericValue = field.value.type === "number" || field.value.type === "resource"}
      {@const low = ranked ? 1 : field.min}
      {@const high = ranked ? field.scale?.length : field.max}
      <div class="tools">
        <button
          type="button"
          disabled={!doc.components.slice(0, index).some((c) => c.kind === field.kind)}
          onclick={() =>
            move(
              doc.components
                .slice(0, index)
                .map((c) => c.kind)
                .lastIndexOf(field.kind) - index,
            )}>{$ui("Move up")}</button>
        <button
          type="button"
          disabled={!doc.components.slice(index + 1).some((c) => c.kind === field.kind)}
          onclick={() => move(doc.components.slice(index + 1).findIndex((c) => c.kind === field.kind) + 1)}
          >{$ui("Move down")}</button>
        <button type="button" onclick={() => add(true)}>{$ui("Duplicate field")}</button>
        <button type="button" onclick={() => patch({ hidden: field.hidden ? undefined : true })}
          >{field.hidden ? $ui("Show field") : $ui("Hide field")}</button>
        <button type="button" onclick={remove} disabled={refs.protected}>{$ui("Remove field")}</button>
      </div>
      {#if refs.protected}<p>
          {#if refs.formulas.length}{$ui("Used in {0}.", refs.formulas.join(", "))}{" "}
          {/if}
          {#if refs.entries.length}{$ui(
              refs.entries.length === 1 ? "Recorded in {0} entry." : "Recorded in {0} entries.",
              refs.entries.length,
            )}{" "}
          {/if}
          {#if changes.some((c) => c.invalid)}{$ui("Some history could not be read.")}{" "}
          {/if}
          {$ui("Hide this field to preserve references.")}
        </p>{/if}
      <label
        >{$ui("Field name")}<input
          bind:this={nameInput}
          aria-label={$ui("Field name")}
          maxlength="80"
          value={field.name}
          oninput={(e) => patch({ name: e.currentTarget.value })} /></label>
      {#if !original}
        <label
          >{$ui("Field kind")}<select
            aria-label={$ui("Field kind")}
            value={field.kind}
            disabled={refs.protected}
            onchange={(event) => {
              const kind = event.currentTarget.value as ProfileComponentKind;
              event.currentTarget.value = field.kind;
              void changeKind(kind);
            }}>
            {#each PROFILE_COMPONENT_KINDS as k}<option value={k}
                >{$ui(k).replace(/^[a-z]/, (letter) => letter.toUpperCase())}</option
              >{/each}
          </select></label>
      {/if}
      <details>
        <summary>{$ui("Advanced")}</summary>
        <small>{$ui("Field ID")} · <code>{field.id}</code></small>
      </details>
      {#if numericValue}
        <div class="tools">
          {#each ["min", "max"] as bound}
            <label
              >{bound === "min" ? $ui("Minimum") : $ui("Maximum")}<input
                aria-label={bound === "min" ? $ui("Minimum") : $ui("Maximum")}
                disabled={locked}
                type="number"
                step="any"
                value={(bound === "min" ? field.min : field.max) ?? ""}
                oninput={(e) => patch({ [bound]: numeric(e.currentTarget) })} /></label>
          {/each}
          <label
            >{$ui("Unit")}<input
              disabled={locked ||
                (original?.components.some((c) => c.id === field.id) && field.value.type === "resource")}
              value={field.unit ?? (field.value.type === "resource" ? (field.value.unit ?? "") : "")}
              oninput={(e) => {
                const unit = e.currentTarget.value || undefined;
                patch(
                  field.value.type === "resource" ? { value: { ...field.value, unit: unit ?? null }, unit } : { unit },
                );
              }} /></label>
        </div>
      {/if}
      {#if ranked}
        <strong>{$ui("Scale · lowest first")}</strong>
        {#each field.scale ?? [] as option, i}
          <div class="tools">
            <input
              aria-label={$ui("Rank {0}", i + 1)}
              disabled={locked}
              value={option}
              oninput={(e) => rank(i, e.currentTarget.value)} />
            <button
              type="button"
              aria-label={$ui("Raise {0}", option)}
              disabled={locked || i === (field.scale?.length ?? 0) - 1}
              onclick={() => rank(i, undefined, 1)}>↓</button>
            <button
              type="button"
              aria-label={$ui("Lower {0}", option)}
              disabled={locked || i === 0}
              onclick={() => rank(i, undefined, -1)}>↑</button>
            <button type="button" disabled={locked} onclick={() => rank(i)}>{$ui("Remove rank")}</button>
          </div>
        {/each}
        <button type="button" disabled={locked} onclick={() => rank(field.scale?.length ?? 0, "")}
          >{$ui("Add rank")}</button>
      {/if}
      {#if field.kind === "derived"}
        {@const fixed = !!changes.length && original?.components.some((c) => c.id === selected)}
        <label
          >{$ui("Formula")}<input
            aria-label={$ui("Formula")}
            bind:this={formulaInput}
            disabled={fixed}
            value={field.formula ?? ""}
            oninput={(e) => patch({ formula: e.currentTarget.value })} /></label>
        <select
          aria-label={$ui("Insert field")}
          disabled={fixed}
          onchange={(e) => {
            void insertRef(e.currentTarget.value);
            e.currentTarget.value = "";
          }}>
          <option value="">{$ui("Insert field by name…")}</option>
          {#each doc.components.filter((c) => c.id !== selected && c.value.type !== "text") as c}<option value={c.id}
              >{c.name}</option
            >{/each}
        </select>
        <small>{$ui("Use field IDs in braces. Supports min, max, avg, floor and round.")}</small>
        <output
          >{$ui("Result · {0}", formatProfileValue(field, computed.get(field.id)) || "—")}{missing.length
            ? $ui(" · Missing {0}", missing.join(", "))
            : ""}</output>
      {:else if !original}
        <strong>{$ui("Starting default")}</strong>
        {#key field.id}
          <ProfileValueEditor
            profile={{ schemaVersion: 1, components: [field] }}
            showHidden
            onchange={(next) => patch({ value: next.components[0].value })} />
        {/key}
      {/if}
      {#if original}
        <label
          >{$ui("Author pin")}<select
            aria-label={$ui("Author pin")}
            value={field.pin?.kind ?? ""}
            onchange={(e) => {
              const kind = e.currentTarget.value;
              patch({ pin: kind === "strength" || kind === "weakness" ? { kind, note: field.pin?.note } : undefined });
            }}>
            <option value="">{$ui("No pin")}</option><option value="strength">{$ui("Strength")}</option><option
              value="weakness">{$ui("Weakness")}</option>
          </select></label>
        {#if field.pin}
          <label
            >{$ui("Author note")}<input
              aria-label={$ui("Author note")}
              value={field.pin.note ?? ""}
              placeholder={$ui("Optional context")}
              oninput={(e) => patch({ pin: { kind: field.pin!.kind, note: e.currentTarget.value } })} /></label>
          <small>{$ui("Shown at every date on this Profile only. The pin is independent of score rules.")}</small>
        {/if}
      {/if}
      {#if field.bands || (field.kind !== "derived" && field.kind !== "resource" && (field.value.type === "rank" || field.value.type === "number") && low != null && high != null && low < high)}
        <label
          >{$ui("Highlight rules")}<select
            aria-label={$ui("Highlight rules")}
            value={field.bands?.direction ?? ""}
            onchange={(e) => {
              const direction = e.currentTarget.value as "higher" | "lower";
              patch({
                bands: direction
                  ? { direction, low: field.bands?.low ?? low ?? 0, high: field.bands?.high ?? high ?? 1 }
                  : undefined,
              });
            }}>
            <option value="">{$ui("Neutral")}</option><option value="higher">{$ui("Higher is better")}</option><option
              value="lower">{$ui("Lower is better")}</option>
          </select></label>
        {#if field.bands}
          {@const bands = field.bands}
          <div class="tools">
            {#each ["low", "high"] as key}
              {@const threshold = key === "low" ? bands.low : bands.high}
              <label
                >{key === "low" ? $ui("At or below") : $ui("At or above")}<input
                  aria-label={key === "low" ? $ui("Low threshold") : $ui("High threshold")}
                  type="number"
                  step={ranked ? "1" : "any"}
                  value={threshold}
                  oninput={(e) => patch({ bands: { ...bands, [key]: e.currentTarget.valueAsNumber } })} />
                <small
                  >{ranked ? (field.scale?.[threshold - 1] ?? "—") : threshold} · {(key === "high") ===
                  (bands.direction === "higher")
                    ? $ui("Strength")
                    : $ui("Weakness")}</small
                ></label>
            {/each}
          </div>
          <span>{$ui("Sample · {0}", profileHighlight(field) ? $ui(profileHighlight(field)!) : $ui("Neutral"))}</span>
        {/if}
      {/if}
    {:else}<p>{$ui("Add a field to begin.")}</p>{/if}
  </section>
</div>
{#each errors as problem}<p role="alert">{problem}</p>{/each}
<details><summary>{$ui("Live Profile preview")}</summary><ProfileCard profile={doc} /></details>

<style>
.definition {
  display: grid;
  grid-template-columns: minmax(140px, 30%) minmax(0, 1fr);
  gap: 16px;
  color: var(--ink);
  font-size: 12px;
}
aside,
section {
  min-width: 0;
  overflow-wrap: anywhere;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
aside {
  max-height: 390px;
  overflow: auto;
  background: var(--canvas);
  border-radius: 10px;
  padding: 10px;
}
h4 {
  margin: 6px 0 0;
  color: var(--ink-soft);
}
.tools {
  display: flex;
  gap: 8px;
  align-items: end;
  flex-wrap: wrap;
  color: var(--ink-soft);
  font-size: 12px;
}
.tools label,
.tools input {
  flex: 1 1 86px;
  min-width: 0;
}
input,
select,
button {
  --control-min-height: 32px;
  font: inherit;
  box-sizing: border-box;
  border: 1px solid var(--line-strong);
  color: var(--ink);
  background: var(--surface);
  padding: 7px 9px;
  min-width: 0;
  max-width: 100%;
  border-radius: 7px;
}
label {
  display: grid;
  gap: 4px;
  min-width: 0;
}
button,
summary {
  cursor: pointer;
  font-size: 12px;
}
button:disabled {
  opacity: 0.45;
  cursor: default;
}
aside button {
  text-align: left;
  border-color: transparent;
  background: transparent;
}
button:hover,
button[aria-pressed="true"] {
  background: var(--surface-muted);
  border-color: var(--accent);
}
p,
small {
  margin: 0;
  color: var(--ink-soft);
}
[role="alert"] {
  color: var(--danger);
  font-size: 12px;
}
@media (max-width: 640px) {
  .definition {
    grid-template-columns: minmax(0, 1fr);
  }
  aside {
    max-height: 145px;
  }
}
</style>
