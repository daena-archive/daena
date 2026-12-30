<script lang="ts">
import { manifestText } from "$lib/i18n/manifest-copy";
import { ui } from "$lib/i18n/ui";
import type { FieldDefinition } from "$lib/project/client";
import DateEditor from "$lib/date/DateEditor.svelte";
import RelationshipPicker from "$lib/RelationshipPicker.svelte";
import { GREGORIAN_CALENDAR_ID } from "$lib/date";
import type {
  AsyncEntityResolveFn,
  AsyncEntitySearchFn,
  AsyncEntitySearchPage,
} from "$lib/entity-lifecycle/asyncEntityQuery";

export type SchemaFieldValue = unknown;

let {
  pluginId = null,
  field,
  value = $bindable(),
  required = false,
  min,
  disabled = false,
  readOnly = false,
  idPrefix = "schema-field",
  class: className = "",
  search,
  resolveSelected,
  calendars = [],
  calendar = null,
  selectedCalendarId = GREGORIAN_CALENDAR_ID,
  onChange,
  onClearDate,
  onSelectCalendar,
}: {
  pluginId?: string | null;
  field: FieldDefinition;
  value?: SchemaFieldValue;
  required?: boolean;
  min?: number;
  disabled?: boolean;
  readOnly?: boolean;
  idPrefix?: string;
  class?: string;
  search?: AsyncEntitySearchFn;
  resolveSelected?: AsyncEntityResolveFn;
  calendars?: unknown[];
  calendar?: unknown;
  selectedCalendarId?: string;
  onChange?: (value: SchemaFieldValue) => void;
  onClearDate?: () => void;
  onSelectCalendar?: (id: string) => void;
} = $props();

const label = $derived($manifestText(pluginId, "field", field.key, field.label));
const inputId = $derived(`${idPrefix}-${field.key}`);
const locked = $derived(disabled || readOnly);

function emit(next: SchemaFieldValue) {
  value = next;
  onChange?.(next);
}

function updateEnum(event: Event, multiple: boolean) {
  const select = event.currentTarget as HTMLSelectElement;
  if (multiple) {
    emit(
      Array.from(select.selectedOptions)
        .map((option) => option.value)
        .filter(Boolean),
    );
    return;
  }
  emit(select.value);
}

const stubSearch: AsyncEntitySearchFn = async (query): Promise<AsyncEntitySearchPage> => ({
  items: [],
  total: 0,
  offset: query.offset,
  limit: query.limit,
  hasMore: false,
});

const stubResolve: AsyncEntityResolveFn = async (ids) => ids.map((id) => ({ id, name: id, entityType: null }));

const selectedIds = $derived(
  Array.isArray(value) ? (value as string[]) : typeof value === "string" && value ? [value] : [],
);

let dateEditorOpen = $state(false);
const hasDateValue = $derived(value != null && value !== "");
</script>

<div class="schema-field-input {className}" class:is-readonly={readOnly} data-field-key={field.key}>
  <label class="schema-field-label" for={inputId}>
    <span>
      {label}
      {#if required}<b aria-hidden="true">*</b>{/if}
    </span>
  </label>

  {#if field.type === "relationship"}
    <RelationshipPicker
      {label}
      {field}
      search={search ?? stubSearch}
      resolveSelected={resolveSelected ?? stubResolve}
      {selectedIds}
      onChange={(ids) => emit(ids)} />
  {:else if field.type === "text"}
    <textarea
      id={inputId}
      {required}
      disabled={locked}
      readonly={readOnly}
      rows={className.includes("create-input-field") && !["summary", "synopsis", "description"].includes(field.key)
        ? 1
        : 3}
      value={String(value ?? "")}
      placeholder={$ui("Add {0}", label.toLowerCase())}
      oninput={(event) => emit((event.currentTarget as HTMLTextAreaElement).value)}></textarea>
  {:else if field.type === "number"}
    <input
      id={inputId}
      type="number"
      {min}
      aria-invalid={min !== undefined && Number(value) < min}
      {required}
      disabled={locked}
      readonly={readOnly}
      value={String(value ?? "")}
      placeholder={$ui("Add {0}", label.toLowerCase())}
      oninput={(event) => emit((event.currentTarget as HTMLInputElement).value)} />
  {:else if field.type === "boolean"}
    <label class="schema-field-checkbox" for={inputId}>
      <input
        id={inputId}
        type="checkbox"
        disabled={locked}
        checked={value === true}
        onchange={(event) => emit((event.currentTarget as HTMLInputElement).checked)} />
      <span>{$ui("Yes")}</span>
    </label>
  {:else if field.type === "enum"}
    <select
      id={inputId}
      {required}
      disabled={locked}
      multiple={field.multiple ?? false}
      value={field.multiple ? (Array.isArray(value) ? value : []) : String(value ?? "")}
      onchange={(event) => updateEnum(event, field.multiple ?? false)}>
      <option value="">{$ui("Choose {0}", label.toLowerCase())}</option>
      {#each field.options ?? [] as option}
        <option value={option}>{$manifestText(pluginId, "option", field.key + "/" + option, option)}</option>
      {/each}
    </select>
  {:else if field.type === "oneof"}
    <select
      id={inputId}
      {required}
      disabled={locked}
      value={String(value ?? "")}
      onchange={(event) => emit((event.currentTarget as HTMLSelectElement).value)}>
      <option value="">{$ui("Choose {0}", label.toLowerCase())}</option>
      {#each field.options ?? [] as option}
        <option value={option}>{$manifestText(pluginId, "option", field.key + "/" + option, option)}</option>
      {/each}
      {#each (field as FieldDefinition & { oneOf?: Array<{ label: string; options?: string[] }> }).oneOf ?? [] as variant}
        {#each variant.options ?? [] as opt}
          <option value={opt}
            >{$manifestText(pluginId, "variant", field.key, variant.label)}: {$manifestText(
              pluginId,
              "option",
              field.key + "/" + opt,
              opt,
            )}</option>
        {/each}
      {/each}
    </select>
  {:else if field.type === "date"}
    {#if hasDateValue || dateEditorOpen || readOnly}
      <DateEditor
        {label}
        {value}
        calendar={calendar as any}
        calendars={calendars as any}
        {selectedCalendarId}
        onChange={(next) => {
          emit(next);
          dateEditorOpen = true;
        }}
        onClear={() => {
          onClearDate?.();
          emit(null);
          dateEditorOpen = false;
        }}
        onSelectCalendar={(id) => onSelectCalendar?.(id)} />
    {:else}
      <button class="date-empty" type="button" disabled={locked} onclick={() => (dateEditorOpen = true)}>
        {$ui("Add a date")}
      </button>
    {/if}
  {:else}
    <input
      id={inputId}
      type="text"
      {required}
      disabled={locked}
      readonly={readOnly}
      value={String(value ?? "")}
      oninput={(event) => emit((event.currentTarget as HTMLInputElement).value)} />
  {/if}
</div>

<style>
.schema-field-input {
  display: grid;
  gap: 0.35rem;
  margin-top: 10px;
}

.schema-field-input.create-input-field {
  display: block;
  margin-top: 16px;
  font: var(--type-row);
  gap: 0;
}

.schema-field-label span {
  display: inline-flex;
  gap: 0.25rem;
  align-items: baseline;
  font-size: 0.82rem;
  font-weight: 600;
  color: var(--text-muted, #5c645f);
}

.schema-field-input.create-input-field .schema-field-label {
  display: block;
  margin-bottom: 6px;
}

.schema-field-input.create-input-field .schema-field-label span {
  display: block;
  font: var(--type-row);
  font-weight: 600;
  color: var(--ink);
  overflow-wrap: anywhere;
}

.schema-field-label b {
  color: var(--danger, #a33);
}

.schema-field-input.create-input-field .schema-field-label b {
  margin-left: 3px;
  color: var(--danger);
}

.schema-field-input :global(textarea),
.schema-field-input :global(input[type="number"]),
.schema-field-input :global(input[type="text"]),
.schema-field-input :global(select) {
  box-sizing: border-box;
  width: 100%;
  min-height: var(--control-min-height);
  border: 1px solid var(--line);
  border-radius: 8px;
  padding: 9px 10px;
  background: var(--canvas);
  color: var(--ink);
  font: inherit;
}

.schema-field-input :global(select:not([multiple])) {
  appearance: none;
  -webkit-appearance: none;
  height: var(--control-min-height);
  padding: 0 10px;
  padding-right: 30px;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%2377766d' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 10px center;
  cursor: pointer;
}

.schema-field-input.create-input-field :global(textarea),
.schema-field-input.create-input-field :global(input[type="number"]),
.schema-field-input.create-input-field :global(input[type="text"]),
.schema-field-input.create-input-field :global(select) {
  box-sizing: border-box;
  min-height: var(--control-min-height);
  min-width: 0;
  padding: 10px 12px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background-color: var(--surface);
  font: var(--type-row);
}

.schema-field-input.create-input-field :global(input[type="number"]),
.schema-field-input.create-input-field :global(input[type="text"]),
.schema-field-input.create-input-field :global(select:not([multiple])) {
  height: max(44px, var(--control-min-height));
  padding: 0 12px;
}

.schema-field-input.create-input-field :global(select:not([multiple])) {
  padding-right: 30px;
}

.schema-field-input :global(textarea) {
  resize: vertical;
}

.schema-field-input.create-input-field :global(textarea) {
  min-height: 44px;
  field-sizing: content;
  max-height: 14rem;
}
.schema-field-input.create-input-field :global(textarea[rows="3"]) {
  min-height: 84px;
  line-height: 1.5;
}

.schema-field-input.create-input-field :global(textarea:focus),
.schema-field-input.create-input-field :global(input:focus),
.schema-field-input.create-input-field :global(select:focus) {
  border-color: var(--link-ink);
  outline: 1px solid var(--link-ink);
  outline-offset: 0;
}

.schema-field-checkbox {
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  min-height: var(--control-min-height);
}

.schema-field-input.create-input-field .schema-field-checkbox {
  min-height: var(--control-min-height);
  color: var(--ink);
}

.date-empty {
  justify-self: start;
  min-height: var(--control-min-height);
  border: 1px dashed var(--line);
  border-radius: 8px;
  padding: 9px 10px;
  background: transparent;
  color: var(--accent);
  font-size: 12px;
  cursor: pointer;
}

.schema-field-input.create-input-field .date-empty {
  width: fit-content;
  padding: 8px 10px;
  border-color: var(--control-border);
  border-radius: var(--control-radius);
  color: var(--link-ink);
  font: var(--type-control);
}

.is-readonly :global(textarea),
.is-readonly :global(input),
.is-readonly :global(select) {
  opacity: 0.85;
}
</style>
