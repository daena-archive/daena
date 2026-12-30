<script lang="ts">
import "$lib/shell/dialog-controls.css";
import { manifestText, schemaLabels } from "$lib/i18n/manifest-copy";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { X, CalendarDays } from "@lucide/svelte";
import { relationshipDescription } from "../../packages/modules/relationship-copy.ts";
import type { FieldDefinition } from "../../packages/module-api/src/index";
import type { Entity, Relationship } from "$lib/project/client";
import type { CalendarDefinition } from "../../packages/modules/timeline/src/calendar";
import {
  GREGORIAN_CALENDAR_ID,
  reversedDateRange,
  isGregorianCalendarId,
  parseCalendarDate,
  serializeCalendarDate,
  type CalendarDate,
} from "$lib/date";
import DateEditor from "$lib/date/DateEditor.svelte";

type Metadata = Record<string, unknown>;
type MetadataField = {
  key: string;
  label: string;
  type: "text" | "number" | "boolean" | "date" | "enum" | "oneof";
  required?: boolean | null;
  options?: string[] | null;
  oneOf?: Array<{ label: string; type: string; options?: string[] | null }>;
};
type RelationshipDefinition = FieldDefinition & { metadataFields?: MetadataField[] };

let {
  relationship,
  definition,
  pluginId,
  entities,
  calendarDefinitions = {},
  onSave,
  onClose,
}: {
  relationship: Relationship;
  definition: RelationshipDefinition | null;
  pluginId?: string;
  entities: Entity[];
  calendarDefinitions?: Record<string, CalendarDefinition>;
  onSave: (metadata: Metadata) => void | Promise<void>;
  onClose: () => void;
} = $props();

let dialogElement = $state<HTMLDivElement | null>(null);
// The dialog is mounted per relationship, so initialize its editable draft once.
// svelte-ignore state_referenced_locally
let draft = $state<Metadata>(parseMetadata(relationship.metadata));
let fieldErrors = $state<Record<string, string>>({});
let saveError = $state("");
let saving = $state(false);
let lastFocused: Element | null = null;
let dateEditorOpen = $state<Record<string, boolean>>({});
let dateCalendarByField = $state<Record<string, string>>({});

function metadataText(kind: "metadata" | "metadataOption" | "variant", key: string, source: string) {
  const translated = $manifestText(pluginId, kind, relationship.relationship_type + "/" + key, source);
  if (kind === "metadataOption" && translated === source && relationship.relationship_type.startsWith("family_"))
    return translated.charAt(0).toUpperCase() + translated.slice(1);
  return translated;
}
const metadataFields = () =>
  (definition?.metadataFields ?? []).map((field) => ({
    ...field,
    label: metadataText("metadata", field.key, field.label),
  }));
const sourceName = () =>
  entities.find((entity) => entity.id === relationship.source_id)?.name ?? relationship.source_id;
const targetEntity = () => entities.find((entity) => entity.id === relationship.target_id);
const targetName = () => targetEntity()?.name ?? relationship.target_id;
const titleId = () => `relationship-metadata-title-${relationship.id}`;

function parseMetadata(raw: string): Metadata {
  try {
    const parsed: unknown = JSON.parse(raw || "{}");
    return typeof parsed === "object" && parsed !== null && !Array.isArray(parsed) ? (parsed as Metadata) : {};
  } catch {
    return {};
  }
}

function hasValue(value: unknown): boolean {
  return value !== undefined && value !== null && !(typeof value === "string" && value.trim() === "");
}

function valueFor(key: string): unknown {
  return draft[key];
}

function textValue(key: string): string {
  const value = valueFor(key);
  return value === undefined || value === null ? "" : String(value);
}

function setValue(key: string, value: unknown) {
  draft = { ...draft, [key]: value };
  const nextErrors = { ...fieldErrors };
  delete nextErrors[key];
  if (key === "kind") delete nextErrors.customLabel;
  fieldErrors = nextErrors;
  saveError = "";
}

function isValidDate(value: unknown): boolean {
  return parseCalendarDate(value) !== null;
}

function invalidMessage(field: MetadataField, value: unknown): string {
  if (field.required && !hasValue(value)) return $ui("{0} is required.", field.label);
  if (!hasValue(value)) return "";
  if (field.type === "text" && typeof value !== "string") return $ui("{0} must be text.", field.label);
  if (field.type === "number" && (typeof value !== "number" || !Number.isFinite(value))) {
    return $ui("{0} must be a number.", field.label);
  }
  if (field.type === "boolean" && typeof value !== "boolean")
    return $ui("{0} must be enabled or disabled.", field.label);
  if (field.type === "date" && !isValidDate(value)) return $ui("{0} must be a valid date.", field.label);
  if (field.type === "enum" && !field.options?.includes(String(value))) {
    return $ui("{0} must use one of the configured options.", field.label);
  }
  if ((field as any).type === "oneof") {
    const opts =
      field.options ??
      ((field as any).oneOf as Array<{ options?: string[] }> | undefined)?.flatMap((v) => v.options ?? []) ??
      [];
    if (!opts.includes(String(value))) return $ui("{0} must use one of the configured options.", field.label);
  }
  return "";
}

// --- Calendar-aware helpers (mirrors inspector) ---
function worldCalendars() {
  return entities.filter((entity) => entity.entity_type === "daena.timeline:calendar" && !entity.deleted);
}
function calendarDefinitionForId(calendarId: string | undefined): CalendarDefinition | null {
  if (isGregorianCalendarId(calendarId)) return null;
  return calendarDefinitions[calendarId!] ?? null;
}
function calendarIdForStoredDate(date: Partial<CalendarDate> | null | undefined, fallback: string | undefined): string {
  if (date?.calendar) return date.calendar;
  return fallback || GREGORIAN_CALENDAR_ID;
}
function dateForKey(key: string): CalendarDate | null {
  return parseCalendarDate(draft[key]);
}
function selectedCalendarId(key: string): string {
  return calendarIdForStoredDate(dateForKey(key), dateCalendarByField[key]);
}
function definitionForDateKey(key: string): CalendarDefinition | null {
  return calendarDefinitionForId(selectedCalendarId(key));
}
function setDateCalendar(key: string, calendarId: string) {
  dateCalendarByField = { ...dateCalendarByField, [key]: calendarId };
  const previous = dateForKey(key);
  if (!previous) {
    dateEditorOpen = { ...dateEditorOpen, [key]: true };
    return;
  }
  setValue(key, serializeCalendarDate({ ...previous, calendar: calendarId }));
}
function openDateEditor(key: string) {
  dateEditorOpen = { ...dateEditorOpen, [key]: true };
  dateCalendarByField = { ...dateCalendarByField, [key]: dateCalendarByField[key] ?? GREGORIAN_CALENDAR_ID };
}
function clearDateField(key: string) {
  setValue(key, "");
  dateEditorOpen = { ...dateEditorOpen, [key]: false };
  const next = { ...dateCalendarByField };
  delete next[key];
  dateCalendarByField = next;
}

async function submit() {
  if (saving) return;
  const next = { ...draft };
  const errors: Record<string, string> = {};
  for (const field of metadataFields()) {
    const message = invalidMessage(field, next[field.key]);
    if (message) errors[field.key] = message;
    if (!hasValue(next[field.key])) delete next[field.key];
  }
  if (
    next.kind === "custom" &&
    metadataFields().some((field) => field.key === "customLabel") &&
    !textValue("customLabel").trim()
  )
    errors.customLabel = $ui("Enter a custom label.");
  if (Object.keys(errors).length > 0) {
    fieldErrors = errors;
    return;
  }
  saving = true;
  saveError = "";
  try {
    await onSave(next);
    onClose();
  } catch (cause) {
    saveError = cause instanceof Error ? cause.message : $ui("Could not save relationship details.");
  } finally {
    saving = false;
  }
}

function focusableElements(): HTMLElement[] {
  return Array.from(
    dialogElement?.querySelectorAll<HTMLElement>(
      'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
    ) ?? [],
  );
}

onMount(() => {
  lastFocused = document.activeElement;
  void tick().then(() => focusableElements()[0]?.focus());
  const handleKeydown = (event: KeyboardEvent) => {
    if (event.key === "Escape" && !event.isComposing) {
      event.preventDefault();
      event.stopPropagation();
      if (!saving) onClose();
      return;
    }
    if (event.key !== "Tab") return;
    const focusable = focusableElements();
    if (focusable.length === 0) {
      event.preventDefault();
      dialogElement?.focus();
      return;
    }
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };
  window.addEventListener("keydown", handleKeydown, true);
  return () => {
    window.removeEventListener("keydown", handleKeydown, true);
    if (lastFocused instanceof HTMLElement && lastFocused.isConnected) lastFocused.focus();
  };
});
</script>

<div
  class="relationship-metadata-backdrop"
  role="presentation"
  onclick={() => {
    if (!saving) onClose();
  }}>
  <div
    bind:this={dialogElement}
    class="relationship-metadata-dialog form-dialog"
    role="dialog"
    tabindex="-1"
    aria-modal="true"
    aria-labelledby={titleId()}
    aria-describedby={titleId() + "-endpoints"}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => event.stopPropagation()}>
    <header class="relationship-metadata-header form-heading">
      <div>
        <h2 id={titleId()}>
          {$ui(
            "Edit {0}",
            definition?.label
              ? $manifestText(pluginId, "field", definition.key, definition.label)
              : $schemaLabels.relationship(relationship.relationship_type),
          )}
        </h2>
        <p class="relationship-summary" id={titleId() + "-endpoints"}>
          {relationshipDescription(
            relationship.relationship_type,
            sourceName(),
            targetName(),
            $schemaLabels.relationship(relationship.relationship_type),
          )}
        </p>
      </div>
      <button
        type="button"
        class="relationship-metadata-close"
        disabled={saving}
        aria-label={$ui("Close relationship details")}
        onclick={onClose}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
    </header>

    {#if metadataFields().length === 0}
      <div class="relationship-metadata-empty">
        <strong>{$ui("No configurable properties for this relationship type")}</strong>
        <p>
          {$ui("The relationship target is")} <b>{targetName()}</b>{$ui(
            ". Its metadata is managed outside this module.",
          )}
        </p>
      </div>
      <footer class="relationship-metadata-actions form-actions">
        <button type="button" class="primary-button" onclick={onClose}>{$ui("Close")}</button>
      </footer>
    {:else}
      <form
        class="relationship-metadata-form"
        onsubmit={(event) => {
          event.preventDefault();
          void submit();
        }}>
        {#each metadataFields() as field (field.key)}
          <div
            class="relationship-metadata-field"
            class:date-prompt={field.type === "date" && !dateForKey(field.key) && !dateEditorOpen[field.key]}>
            {#if field.type === "date"}
              <span class="relationship-metadata-field-label"
                >{field.label}{#if field.required}
                  <small>{$ui("Required")}</small>{/if}</span>
              {#if dateForKey(field.key) || dateEditorOpen[field.key]}
                <DateEditor
                  label={field.label}
                  value={draft[field.key]}
                  calendar={definitionForDateKey(field.key)}
                  calendars={worldCalendars()}
                  selectedCalendarId={selectedCalendarId(field.key)}
                  onChange={(next) => setValue(field.key, next)}
                  onClear={() => clearDateField(field.key)}
                  onSelectCalendar={(id) => setDateCalendar(field.key, id)} />
              {:else}<button class="date-empty" type="button" onclick={() => openDateEditor(field.key)}
                  ><CalendarDays size={16} aria-hidden="true" />{$ui("Add a date")}</button
                >{/if}
            {:else if field.type === "boolean"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}
                    <small>{$ui("Required")}</small>{/if}</span>
                <input
                  id={`relationship-${relationship.id}-${field.key}`}
                  type="checkbox"
                  checked={valueFor(field.key) === true}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLInputElement).checked)} />
              </label>
            {:else if field.type === "number"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}
                    <small>{$ui("Required")}</small>{/if}</span>
                <input
                  id={`relationship-${relationship.id}-${field.key}`}
                  type="number"
                  class="control-field"
                  value={textValue(field.key)}
                  oninput={(event) => {
                    const raw = (event.currentTarget as HTMLInputElement).value;
                    setValue(field.key, raw === "" ? "" : Number(raw));
                  }} />
              </label>
            {:else if field.type === "enum"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}
                    <small>{$ui("Required")}</small>{/if}</span>
                <select
                  class="control-field"
                  id={`relationship-${relationship.id}-${field.key}`}
                  value={textValue(field.key)}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLSelectElement).value)}>
                  <option value="">{$ui("Choose {0}", field.label.toLowerCase())}</option>
                  {#each field.options ?? [] as option}<option value={option}
                      >{metadataText("metadataOption", field.key, option)}</option
                    >{/each}
                </select>
              </label>
            {:else if (field as any).type === "oneof"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}
                    <small>{$ui("Required")}</small>{/if}</span>
                <select
                  class="control-field"
                  id={`relationship-${relationship.id}-${field.key}`}
                  value={textValue(field.key)}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLSelectElement).value)}>
                  <option value="">{$ui("Choose {0}", field.label.toLowerCase())}</option>
                  {#each field.options ?? [] as option}<option value={option}
                      >{metadataText("metadataOption", field.key, option)}</option
                    >{/each}
                  {#each (field as any).oneOf ?? [] as variant}
                    {#each variant.options ?? [] as opt}<option value={opt}
                        >{metadataText("variant", field.key, variant.label)}: {metadataText(
                          "metadataOption",
                          field.key,
                          opt,
                        )}</option
                      >{/each}
                  {/each}
                </select>
              </label>
            {:else}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}
                    <small>{$ui("Required")}</small>{/if}</span>
                {#if field.key === "notes" || field.key === "note"}
                  <textarea
                    id={`relationship-${relationship.id}-${field.key}`}
                    class="control-field"
                    rows="3"
                    value={textValue(field.key)}
                    oninput={(event) => setValue(field.key, event.currentTarget.value)}></textarea>
                {:else}
                  <input
                    id={`relationship-${relationship.id}-${field.key}`}
                    class="control-field"
                    type="text"
                    value={textValue(field.key)}
                    oninput={(event) => setValue(field.key, event.currentTarget.value)} />
                {/if}
              </label>
            {/if}
            {#if fieldErrors[field.key]}<small class="relationship-metadata-error" role="alert"
                >{fieldErrors[field.key]}</small
              >{/if}
          </div>
        {/each}
        {#if reversedDateRange(draft.start, draft.end)}<p class="relationship-metadata-error" role="alert">
            {$ui("The end date is earlier than the start date. Save only if this is intentional.")}
          </p>{/if}
        {#if saveError}<p class="relationship-metadata-error" role="alert">{$nativeErrorText(saveError)}</p>{/if}
        <footer class="relationship-metadata-actions form-actions">
          <button type="button" class="quiet-button" disabled={saving} onclick={onClose}>{$ui("Cancel")}</button>
          <button type="submit" class="primary-button" disabled={saving}
            >{saving ? $ui("Saving…") : $ui("Save details")}</button>
        </footer>
      </form>
    {/if}
  </div>
</div>

<style>
.relationship-metadata-backdrop {
  position: fixed;
  z-index: 85;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 18px;
  background: rgba(37, 37, 31, 0.32);
}
.relationship-metadata-dialog {
  width: min(540px, 100%);
  min-width: 0;
  max-height: calc(100dvh - 48px);
  overflow: auto;
  padding: 24px;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--ink);
  box-shadow: var(--shadow-lg);
  container-type: inline-size;
}
.relationship-metadata-header,
.relationship-metadata-actions {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.relationship-summary,
small {
  font: var(--type-control);
  color: var(--secondary-ink);
}
h2 {
  margin: 6px 0 0;
  font: var(--type-subject);
  overflow-wrap: anywhere;
}
.relationship-metadata-close,
.date-empty {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 0;
  min-height: var(--control-min-height);
  border: 0;
  background: transparent;
  font: var(--type-control);
  color: var(--link-ink);
  cursor: pointer;
}
.relationship-metadata-close {
  width: var(--control-min-height);
  justify-content: center;
}
.relationship-metadata-close:hover,
.date-empty:hover {
  background: var(--selection-bg);
}
.relationship-metadata-form {
  display: grid;
  gap: 16px;
  margin-top: 24px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.relationship-metadata-form > * {
  grid-column: 1 / -1;
}
@container (min-width: 380px) {
  .relationship-metadata-form > .date-prompt {
    grid-column: span 1;
  }
}
.relationship-metadata-field,
label {
  display: grid;
  gap: 6px;
  min-width: 0;
  font: var(--type-control);
}
label:has(input[type="checkbox"]) {
  display: flex;
  align-items: center;
}
.relationship-metadata-field small {
  margin-inline-start: 6px;
}
textarea.control-field {
  font: var(--type-row);
  resize: vertical;
}
.relationship-metadata-error {
  margin: 0;
  color: var(--danger);
  font: var(--type-control);
}
.relationship-metadata-actions {
  flex-wrap: wrap;
  justify-content: flex-end;
  margin: 8px -24px -24px;
  padding: 16px 24px;
  border-top: 1px solid var(--line);
}
</style>
