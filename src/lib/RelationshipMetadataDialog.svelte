<script lang="ts">
import { manifestText, schemaLabels } from "$lib/i18n/manifest-copy";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { X, ArrowRight } from "@lucide/svelte";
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
  return $manifestText(pluginId, kind, relationship.relationship_type + "/" + key, source);
}
const metadataFields = () => (definition?.metadataFields ?? []).map(field => ({
  ...field, label: metadataText("metadata", field.key, field.label),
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
  if (field.type === "boolean" && typeof value !== "boolean") return $ui("{0} must be enabled or disabled.", field.label);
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
    errors.customLabel = "Enter a custom label.";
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
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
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

<div class="relationship-metadata-backdrop" role="presentation" onclick={onClose}>
  <div
    bind:this={dialogElement}
    class="relationship-metadata-dialog"
    role="dialog"
    tabindex="-1"
    aria-modal="true"
    aria-labelledby={titleId()}
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => event.stopPropagation()}>
    <header class="relationship-metadata-header">
      <div>
        <span class="relationship-metadata-kicker">{$ui("RELATIONSHIP DETAILS")}</span>
        <h2 id={titleId()}>
          {$schemaLabels.relationship(relationship.relationship_type)} · {sourceName()}
          <span style="display:inline-flex;vertical-align:middle" aria-hidden="true"
            ><ArrowRight size={12} strokeWidth={1.8} /></span>
          {targetName()}
        </h2>
      </div>
      <button
        type="button"
        class="relationship-metadata-close"
        aria-label={$ui("Close relationship details")}
        onclick={onClose}><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
    </header>

    {#if metadataFields().length === 0}
      <div class="relationship-metadata-empty">
        <strong>{$ui("No configurable properties for this relationship type")}</strong>
        <p>{$ui("The relationship target is")} <b>{targetName()}</b>{$ui(". Its metadata is managed outside this module.")}</p>
      </div>
      <footer class="relationship-metadata-actions">
        <button type="button" class="relationship-metadata-primary" onclick={onClose}>{$ui("Close")}</button>
      </footer>
    {:else}
      <form
        class="relationship-metadata-form"
        onsubmit={(event) => {
          event.preventDefault();
          void submit();
        }}>
        {#each metadataFields() as field (field.key)}
          <div class="relationship-metadata-field">
            {#if field.type === "date"}
              <span class="relationship-metadata-field-label"
                >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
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
                  >{$ui("Add a date")}</button
                >{/if}
            {:else if field.type === "boolean"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
                <input
                  id={`relationship-${relationship.id}-${field.key}`}
                  type="checkbox"
                  checked={valueFor(field.key) === true}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLInputElement).checked)} />
              </label>
            {:else if field.type === "number"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
                <input
                  id={`relationship-${relationship.id}-${field.key}`}
                  type="number"
                  value={textValue(field.key)}
                  oninput={(event) => {
                    const raw = (event.currentTarget as HTMLInputElement).value;
                    setValue(field.key, raw === "" ? "" : Number(raw));
                  }} />
              </label>
            {:else if field.type === "enum"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
                <select
                  id={`relationship-${relationship.id}-${field.key}`}
                  value={textValue(field.key)}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLSelectElement).value)}>
                  <option value="">{$ui("Choose {0}", field.label.toLowerCase())}</option>
                  {#each field.options ?? [] as option}<option value={option}>{metadataText("metadataOption", field.key, option)}</option>{/each}
                </select>
              </label>
            {:else if (field as any).type === "oneof"}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
                <select
                  id={`relationship-${relationship.id}-${field.key}`}
                  value={textValue(field.key)}
                  onchange={(event) => setValue(field.key, (event.currentTarget as HTMLSelectElement).value)}>
                  <option value="">{$ui("Choose {0}", field.label.toLowerCase())}</option>
                  {#each field.options ?? [] as option}<option value={option}>{metadataText("metadataOption", field.key, option)}</option>{/each}
                  {#each (field as any).oneOf ?? [] as variant}
                    {#each variant.options ?? [] as opt}<option value={opt}>{metadataText("variant", field.key, variant.label)}: {metadataText("metadataOption", field.key, opt)}</option>{/each}
                  {/each}
                </select>
              </label>
            {:else}
              <label for={`relationship-${relationship.id}-${field.key}`}>
                <span
                  >{field.label}{#if field.required}<b aria-hidden="true"> *</b>{/if}</span>
                <input
                  id={`relationship-${relationship.id}-${field.key}`}
                  type="text"
                  value={textValue(field.key)}
                  placeholder={$ui("Add {0}", field.label.toLowerCase())}
                  oninput={(event) => setValue(field.key, (event.currentTarget as HTMLInputElement).value)} />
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
        <footer class="relationship-metadata-actions">
          <button type="button" class="relationship-metadata-secondary" onclick={onClose}>{$ui("Cancel")}</button>
          <button type="submit" class="relationship-metadata-primary" disabled={saving}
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
  width: min(500px, 100%);
  max-height: min(720px, calc(100vh - 36px));
  overflow-y: auto;
  padding: 22px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: 0 24px 70px rgba(38, 42, 33, 0.25);
  outline: none;
}
.relationship-metadata-header,
.relationship-metadata-actions {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}
.relationship-metadata-kicker {
  display: block;
  color: var(--accent);
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.09em;
  text-transform: uppercase;
}
h2 {
  margin: 4px 0 0;
  color: var(--ink);
  font: 700 21px/1.2 var(--font-display, Georgia, serif);
}
.relationship-metadata-close {
  width: 30px;
  height: 30px;
  flex: none;
  border: 0;
  border-radius: 7px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  font-size: 20px;
  line-height: 1;
  cursor: pointer;
}
.relationship-metadata-close:hover,
.relationship-metadata-close:focus-visible {
  background: var(--theme-warning-bg, #ebe6dd);
  color: var(--ink);
  outline: 2px solid rgba(180, 119, 63, 0.2);
  outline-offset: 1px;
}
.relationship-metadata-form {
  display: grid;
  gap: 13px;
  margin-top: 20px;
}
.relationship-metadata-empty p {
  margin: 0;
  color: var(--ink-soft);
  font-size: 12px;
  line-height: 1.55;
}
.relationship-metadata-field {
  display: grid;
  gap: 5px;
}
.relationship-metadata-field label {
  display: grid;
  gap: 6px;
  color: var(--ink);
  font-size: 12px;
  font-weight: 650;
}
.relationship-metadata-field-label {
  color: var(--ink-soft);
  font-size: 10px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  font-weight: 650;
}
.relationship-metadata-field-label b {
  color: var(--accent);
}
.relationship-metadata-field label > span {
  color: var(--ink-soft);
  font-size: 10px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.relationship-metadata-field label > span b {
  color: var(--accent);
}
.relationship-metadata-field input:not([type="checkbox"]),
.relationship-metadata-field select {
  width: 100%;
  min-height: var(--control-min-height);
  padding: 9px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--canvas);
  color: var(--ink);
  font-size: 13px;
  outline: none;
}
.relationship-metadata-field select {
  appearance: none;
  -webkit-appearance: none;
  background-color: var(--canvas);
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' viewBox='0 0 24 24' fill='none' stroke='%2377766d' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 11px center;
  padding-right: 32px;
  cursor: pointer;
}
.relationship-metadata-field input:not([type="checkbox"]):focus,
.relationship-metadata-field select:focus {
  border-color: var(--accent-soft);
  box-shadow: 0 0 0 3px var(--focus-ring);
}
.relationship-metadata-field input[type="checkbox"] {
  width: 18px;
  height: 18px;
  accent-color: var(--accent-dark);
}
.relationship-metadata-error {
  color: var(--theme-danger-text, #a1482f);
  font-size: 11px;
  line-height: 1.4;
}
.relationship-metadata-empty {
  margin-top: 22px;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 9px;
  background: var(--canvas);
}
.relationship-metadata-empty strong {
  display: block;
  margin-bottom: 5px;
  color: var(--ink);
  font-size: 13px;
}
.relationship-metadata-actions {
  align-items: center;
  justify-content: flex-end;
  margin-top: 20px;
}
.relationship-metadata-secondary,
.relationship-metadata-primary {
  padding: 9px 14px;
  border-radius: 8px;
  font-size: 12px;
  font-weight: 650;
  cursor: pointer;
}
.relationship-metadata-secondary {
  border: 1px solid var(--line);
  background: transparent;
  color: var(--ink-soft);
}
.relationship-metadata-primary {
  border: 1px solid var(--accent-dark);
  background: var(--accent-dark);
  color: #fff;
}
.relationship-metadata-primary:disabled {
  cursor: wait;
  opacity: 0.55;
}
.date-empty {
  width: fit-content;
  padding: 8px 10px;
  border: 1px dashed var(--theme-warning-border, #d3c0a9);
  border-radius: 7px;
  border-width: 1px;
  border-style: dashed;
  background: transparent;
  color: var(--accent);
  font-size: 10px;
  cursor: pointer;
}
@media (max-width: 520px) {
  .relationship-metadata-backdrop {
    align-items: end;
    padding: 10px;
  }
  .relationship-metadata-dialog {
    max-height: calc(100vh - 20px);
    padding: 18px;
    border-radius: 12px 12px 8px 8px;
  }
}
</style>
