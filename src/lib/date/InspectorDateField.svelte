<script lang="ts">
import { messages } from "$lib/i18n";
import DateEditor from "$lib/date/DateEditor.svelte";
import { parseCalendarDate } from "$lib/date";
import type { CalendarDefinition } from "../../../packages/modules/timeline/src/calendar";

let {
  label,
  fieldKey,
  value,
  editorOpen = false,
  editorKey = "",
  calendar = null,
  calendars = [],
  selectedCalendarId,
  required = false,
  onChange,
  onClear,
  onSelectCalendar,
  onOpen,
}: {
  label: string;
  fieldKey: string;
  value: unknown;
  editorOpen?: boolean;
  editorKey?: string;
  calendar?: CalendarDefinition | null;
  calendars?: unknown[];
  selectedCalendarId: string;
  required?: boolean;
  onChange: (next: unknown) => void;
  onClear: () => void;
  onSelectCalendar: (id: string) => void;
  onOpen: () => void;
} = $props();

const hasValue = $derived(Boolean(parseCalendarDate(value)));
const showEditor = $derived(hasValue || editorOpen);
</script>

<div class="property-field">
  <span
    >{label}{#if required}<b>*</b>{/if}</span>
  {#if showEditor}
    {#key editorKey || fieldKey}
      <DateEditor
        {label}
        {value}
        {calendar}
        calendars={calendars as any}
        {selectedCalendarId}
        {onChange}
        {onClear}
        {onSelectCalendar} />
    {/key}
  {:else}
    <button class="date-empty" type="button" onclick={onOpen}>{$messages.inspector.addDate}</button>
  {/if}
</div>

<style>
.property-field {
  display: block;
  margin-top: 14px;
}
.property-field > span {
  display: block;
  margin-bottom: 4px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
  overflow-wrap: anywhere;
}
.property-field b {
  margin-left: 3px;
  color: var(--ink);
}
.date-empty {
  width: fit-content;
  min-height: var(--control-min-height);
  padding: 6px 10px;
  border: 1px dashed var(--control-border);
  border-radius: var(--control-radius);
  background: transparent;
  color: var(--link-ink);
  font: var(--type-control);
  cursor: pointer;
}
.date-empty:hover {
  background: var(--selection-bg);
}
</style>
