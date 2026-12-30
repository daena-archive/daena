<script lang="ts">
import { pluginText } from "../../i18n.ts";
import {
  DISTANCE_VALUES,
  EXTRA_DEMONSTRATIVE_AXES,
  EXTRA_PRONOUN_AXES,
  NUMBER_VALUES,
  PARTICIPANT_OPTIONS,
  PERSON_VALUES,
  REPRESENTATION_OPTIONS,
  addCustomAxis,
  addCustomAxisValue,
  addParadigmAxis,
  isPopulatedCell,
  paradigmAxes,
  paradigmCells,
  removeAxisValue,
  removeParadigmAxis,
  renameAxisValue,
  setArgumentAgreement,
  setArgumentParticipants,
  setArgumentRepresentation,
  toggleAxisValue,
  toggleDistance,
  updateParadigmCell,
} from "../../grammar/paradigm";
import type { ParadigmMutation } from "../../grammar/paradigm";
import type {
  ArgumentIndexingConfig,
  ArgumentParticipants,
  ArgumentRepresentation,
  DemonstrativeConfig,
  GrammarSystemRecord,
  ParadigmAxis,
  ParadigmCell,
} from "../../grammar/types";
import { applySystemMutation } from "../../grammar/session";
import ChoiceCards from "../parts/ChoiceCards.svelte";
import Field from "../parts/Field.svelte";
import Group from "../parts/Group.svelte";
import ParadigmGrid from "../parts/ParadigmGrid.svelte";
import TemplateChecks from "../parts/TemplateChecks.svelte";

let {
  draft,
  locked = false,
  confirm,
  referencedIds,
  pronounAxes,
  agreements,
}: {
  draft: GrammarSystemRecord;
  locked?: boolean;
  confirm: (message: string) => Promise<boolean>;
  referencedIds: Set<string>;
  pronounAxes?: ParadigmAxis[];
  agreements: { id: string; title: string }[];
} = $props();

const axes = $derived(paradigmAxes(draft));
const cells = $derived(paradigmCells(draft));

function toChecks(values: { id: string; label: string }[]) {
  return values.map((item) => ({ id: item.id, label: item.label }));
}

let warning = $state("");

async function applyMutation(result: ParadigmMutation) {
  warning = "";
  if (result.blocked?.dependents.length) {
    warning =
      "Change the shared form or choose another source before removing this distinction for " +
      result.blocked.dependents.join(", ") +
      ".";
    return;
  }
  if (result.blocked) {
    const extra = result.blocked.references ? ` ${result.blocked.references} agreement reference(s) will break.` : "";
    if (
      !(await confirm(
        `Removing ${result.blocked.label} will discard ${result.blocked.populated} filled cell(s).${extra} Continue?`,
      ))
    ) {
      return;
    }
    if (result.retry) applySystemMutation(draft, result.retry());
    return;
  }
  await applyTable(result.draft);
}

async function applyTable(next: GrammarSystemRecord) {
  warning = "";
  const added = paradigmAxes(next).find((axis) => !axes.some((a) => a.id === axis.id));
  const filled = cells.filter(isPopulatedCell);
  if (added && filled.length) {
    const retained = new Set(paradigmCells(next).map((cell) => cell.id));
    if (filled.some((cell) => !retained.has(cell.id))) {
      warning = "This table would exceed the cell limit. Remove another distinction first.";
      return;
    }
    if (
      !(await confirm(
        `Move the existing forms to ${added.values[0].label} when adding ${added.label}? Other new cells will be blank.`,
      ))
    )
      return;
  }
  applySystemMutation(draft, next);
}

function handleCell(cellId: string, patch: Partial<Omit<ParadigmCell, "id" | "coordinates">>) {
  warning = "";
  applySystemMutation(draft, updateParadigmCell(draft, cellId, patch));
}
</script>

<Group>
  {#if warning}<p role="alert">{warning}</p>{/if}
  {#if draft.systemId === "pronouns.personal"}
    <p class="language-empty" role="status">
      {$pluginText("Start with person and number. Add other distinctions only if the language uses them.")}
    </p>
    {@render axisChecks("Person", "person", PERSON_VALUES)}
    {@render axisChecks("Number", "number", NUMBER_VALUES)}
    {@render extraAxes(EXTRA_PRONOUN_AXES)}
    <ParadigmGrid {axes} {cells} {locked} oncell={handleCell} />
  {:else if draft.systemId === "pronouns.demonstratives"}
    {@const config = draft.config as DemonstrativeConfig}
    {@const distanceSelected = new Set(
      config.distances ?? axes.find((axis) => axis.id === "distance")?.values.map((item) => item.id),
    )}
    <p class="language-empty" role="status">
      {$pluginText("The grid is generated only from the dimensions you select.")}
    </p>
    <TemplateChecks
      legend={$pluginText("Distance distinctions")}
      options={toChecks(DISTANCE_VALUES)}
      selected={distanceSelected}
      {locked}
      ontoggle={(id) => {
        const template = DISTANCE_VALUES.find((item) => item.id === id);
        if (template) applyMutation(toggleDistance(draft, template, { referenced: referencedIds }));
      }} />
    {@render extraAxes(EXTRA_DEMONSTRATIVE_AXES.filter((axis) => axis.id !== "distance"))}
    <ParadigmGrid {axes} {cells} {locked} oncell={handleCell} />
  {:else if draft.systemId === "verbs.argument-indexing"}
    {@const config = draft.config as ArgumentIndexingConfig}
    <p class="language-empty" role="status">
      {$pluginText(
        "Describe whether the verb changes based on who takes part. This is not always the same as Agreement.",
      )}
    </p>
    <ChoiceCards
      name="participants"
      legend={$pluginText("Do verbs change based on their participants?")}
      options={PARTICIPANT_OPTIONS}
      value={config.participants}
      {locked}
      onselect={(value) => {
        applySystemMutation(draft, setArgumentParticipants(draft, value as ArgumentParticipants, pronounAxes));
      }} />
    {#if config.participants && config.participants !== "none"}
      <ChoiceCards
        name="representation"
        legend={$pluginText("What kind of forms are these?")}
        options={REPRESENTATION_OPTIONS}
        value={config.representation}
        {locked}
        onselect={(value) => {
          applySystemMutation(draft, setArgumentRepresentation(draft, value as ArgumentRepresentation));
        }} />
      {#if agreements.length}
        <Field label={$pluginText("Analyze as Agreement (optional)")}>
          <select
            name="agreementRecordId"
            value={config.agreementRecordId ?? ""}
            disabled={locked}
            onchange={(event) => {
              applySystemMutation(draft, setArgumentAgreement(draft, event.currentTarget.value || undefined));
            }}>
            <option value="">{$pluginText("Do not link an Agreement system")}</option>
            {#each agreements as agreement (agreement.id)}
              <option value={agreement.id}>{agreement.title}</option>
            {/each}
          </select>
        </Field>
      {/if}
      {#if config.representation === "flexible-table"}
        <Field label={$pluginText("Flexible table notes")}>
          <textarea rows="4" name="flexibleNotes" bind:value={config.flexibleNotes} disabled={locked}></textarea>
        </Field>
      {:else if !config.agreementRecordId}
        {@render axisChecks("Person", "person", PERSON_VALUES)}
        {@render axisChecks("Number", "number", NUMBER_VALUES)}
        {@render extraAxes(EXTRA_PRONOUN_AXES)}
        <ParadigmGrid {axes} {cells} {locked} oncell={handleCell} />
      {:else}
        <p class="language-empty" role="status">
          {$pluginText(
            "This display is linked to an Agreement system. Edit the relationship there instead of copying person/number rules.",
          )}
        </p>
      {/if}
    {/if}
  {/if}
</Group>

{#snippet axisChecks(legendText: string, axisId: string, templates: { id: string; label: string }[])}
  {@const axis = axes.find((item) => item.id === axisId)}
  {@const selected = new Set(axis?.values.map((item) => item.id))}
  {@const known = new Set(templates.map((item) => item.id))}
  {@const extras = (axis?.values ?? []).filter((item) => !known.has(item.id))}
  <TemplateChecks
    legend={legendText}
    options={toChecks(templates)}
    {selected}
    {locked}
    ontoggle={(id) => {
      const template = templates.find((item) => item.id === id);
      if (template) applyMutation(toggleAxisValue(draft, axisId, template, { referenced: referencedIds }));
    }} />
  {#each extras as value (value.id)}
    <div class="axis-value">
      <input
        type="checkbox"
        name="axisValue"
        aria-label={`Include ${legendText} value ${value.label || value.id}`}
        checked
        disabled={locked}
        onchange={(event) => {
          event.currentTarget.checked = true;
          void applyMutation(removeAxisValue(draft, axisId, value.id, { referenced: referencedIds }));
        }} />
      <input
        name="label"
        type="text"
        aria-label={`${legendText} value label`}
        bind:value={value.label}
        disabled={locked} />
    </div>
  {/each}
{/snippet}

{#snippet extraAxes(extras: { id: string; label: string; values: { id: string; label: string }[] }[])}
  {#if !locked}
    <select
      aria-label={$pluginText("Add distinction")}
      onchange={(event) => {
        const id = event.currentTarget.value;
        if (!id) return;
        event.currentTarget.value = "";
        void applyTable(
          id === "custom"
            ? addCustomAxis(draft)
            : addParadigmAxis(
                draft,
                extras.find((item) => item.id === id)!,
              ),
        );
      }}>
      <option value="">{$pluginText("Add distinction…")}</option>
      {#each extras.filter((extra) => !axes.some((axis) => axis.id === extra.id)) as extra (extra.id)}
        <option value={extra.id}>{extra.label}</option>
      {/each}
      <option value="custom">{$pluginText("Custom dimension")}</option>
    </select>
  {/if}
  {#each axes.filter((axis) => {
    if (axis.id === "person" || axis.id === "distance") return false;
    if (axis.id === "number") return extras.some((item) => item.id === "number");
    return true;
  }) as axis (axis.id)}
    {@const extra = extras.find((item) => item.id === axis.id)}
    {@render axisChecks(axis.label, axis.id, extra?.values ?? axis.values)}
    {#if !locked}
      <button
        type="button"
        class="language-button secondary"
        onclick={() => {
          applySystemMutation(draft, addCustomAxisValue(draft, axis.id));
        }}>
        {$pluginText("Add value")}
      </button>
      <button
        type="button"
        class="language-button secondary language-danger"
        onclick={() => applyMutation(removeParadigmAxis(draft, axis.id, { referenced: referencedIds }))}>
        {$pluginText("Remove distinction")}
      </button>
    {/if}
  {/each}
{/snippet}

<style>
.axis-value {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border: 1px solid var(--theme-warning-border, #d8c3a5);
  border-radius: 8px;
  background: var(--surface-muted);
}
.axis-value input[type="checkbox"] {
  flex: none;
  width: 16px;
  height: 16px;
  margin: 0;
  accent-color: var(--accent-dark, var(--accent));
  cursor: pointer;
}
.axis-value input:disabled {
  cursor: not-allowed;
}
.axis-value input[type="checkbox"]:focus-visible {
  outline: 2px solid var(--accent-dark);
  outline-offset: 2px;
}
select,
input[type="text"] {
  box-sizing: border-box;
  width: 100%;
  min-width: 0;
  padding: 0 10px;
  border: 1px solid var(--theme-neutral-border, var(--line));
  border-radius: 8px;
  background: var(--theme-surface-bg, var(--surface));
  color: var(--ink);
  font: 12px/1.35 var(--font-body, Inter, ui-sans-serif, system-ui, sans-serif);
}
</style>
