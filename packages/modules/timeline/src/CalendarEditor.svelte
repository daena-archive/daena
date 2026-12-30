<script lang="ts">
import { pluginText } from "../../plugin-i18n.ts";
import { tick, untrack } from "svelte";
import type { EntityRecord, ModuleContext, UUID } from "../../../module-api/src/index";
import {
  CALENDAR_DEFINITION_COLLECTION,
  DATE_FORMAT_PRESETS,
  DATE_FORMAT_GUIDE,
  DEFAULT_DATE_FORMAT,
  YEAR_PRESETS,
  applyYearPreset,
  calendarSummary,
  computedYearLength,
  emptyCalendarDefinition,
  epochSummary,
  formatCalendarParts,
  matchYearPreset,
  normalizeCalendarDefinition,
  previewCalendarParts,
  validateCalendarDefinition,
  type CalendarDefinition,
  type CalendarMonth,
  type CalendarNamedUnit,
  type CalendarSeason,
  type YearPresetId,
} from "./calendar";

let {
  context,
  entityId,
  onsaved,
  askLeave,
  onOpenEra,
  onEraCreated,
}: {
  context: ModuleContext;
  entityId: UUID;
  askLeave: (canSave: boolean) => Promise<"save" | "discard" | null>;
  onsaved?: (definition: CalendarDefinition) => void;
  onOpenEra?: (eraId: UUID) => void;
  onEraCreated?: (era: EntityRecord) => void;
} = $props();

let saved = $state<CalendarDefinition>(emptyCalendarDefinition());
let draft = $state<CalendarDefinition>(emptyCalendarDefinition());
let recordId = $state<UUID | null>(null);
let revision = $state("");
let error = $state("");
let open = $state(false);
let saving = $state(false);
let deciding = false;
let backdropPressed = false;
let initialDraft = "";
let loading = $state(true);
let loadFailed = $state(false);
let loadToken = 0;
let helpOpen = $state(false);
let helpTrigger = $state<HTMLButtonElement>();
let helpBox = $state<HTMLDivElement>();
let helpStyle = $state("");
let helpHideTimer: ReturnType<typeof setTimeout> | undefined;
let eras = $state<{ id: UUID; name: string }[]>([]);
let creatingEra = $state(false);
let eraName = $state<string | null>(null);
let eraInput = $state<HTMLInputElement>();
let addEraButton = $state<HTMLButtonElement>();

const issues = $derived(validateCalendarDefinition(draft, $pluginText));
const errors = $derived(issues.filter((issue) => issue.level === "error"));
const yearLength = $derived(computedYearLength(draft));
const activePreset = $derived(matchYearPreset(draft));
const preview = $derived(formatCalendarParts(previewCalendarParts(draft), draft) || "Add months to preview a date");

function newId(prefix: string) {
  return `${prefix}-${crypto.randomUUID().slice(0, 8)}`;
}

async function load() {
  const token = ++loadToken;
  loading = true;
  loadFailed = false;
  error = "";
  try {
    const records = await context.records.list(CALENDAR_DEFINITION_COLLECTION, entityId, { limit: 1 });
    if (token !== loadToken) return;
    const record = records[0];
    recordId = record?.id ?? null;
    revision = record?.revision ?? "";
    saved = record ? normalizeCalendarDefinition(record.value) : emptyCalendarDefinition();
    if (!open) draft = saved;
    loading = false;
    const relationships = await context.relationships.list(entityId);
    if (token !== loadToken) return;
    const eraIds = relationships
      .filter((relationship) => relationship.type === "uses_calendar" && relationship.targetId === entityId)
      .map((relationship) => relationship.sourceId);
    const loadedEras = await Promise.all(eraIds.map((id) => context.entities.get(id)));
    if (token !== loadToken) return;
    eras = loadedEras
      .filter((era): era is EntityRecord => Boolean(era))
      .map((era) => ({ id: era.id, name: era.name }))
      .sort((left, right) => left.name.localeCompare(right.name));
  } catch (cause) {
    if (token !== loadToken) return;
    loadFailed = loading;
    loading = false;
    error = cause instanceof Error ? cause.message : String(cause);
  }
}

function payload(definition: CalendarDefinition): CalendarDefinition {
  return JSON.parse(
    JSON.stringify({
      schemaVersion: 1,
      ...(definition.startingYear !== undefined ? { startingYear: definition.startingYear } : {}),
      ...(definition.epoch ? { epoch: definition.epoch } : {}),
      dateFormat: definition.dateFormat?.trim() || DEFAULT_DATE_FORMAT,
      months: definition.months,
      weekdays: definition.weekdays,
      seasons: definition.seasons,
      ...(definition.allowNegativeYears ? { allowNegativeYears: true } : {}),
      ...(definition.eraLabels && (definition.eraLabels.bce || definition.eraLabels.ce)
        ? { eraLabels: definition.eraLabels }
        : {}),
    }),
  ) as CalendarDefinition;
}

async function persist() {
  if (saving || errors.length > 0) return false;
  saving = true;
  error = "";
  try {
    const value = payload(draft);
    if (recordId) {
      const updated = await context.records.update(CALENDAR_DEFINITION_COLLECTION, recordId, entityId, value, {
        expectedRevision: revision,
      });
      recordId = updated.id;
      revision = updated.revision;
    } else {
      const created = await context.records.create(CALENDAR_DEFINITION_COLLECTION, entityId, value);
      recordId = created.id;
      revision = created.revision;
    }
    saved = normalizeCalendarDefinition(value);
    draft = saved;
    open = false;
    onsaved?.(saved);
    return true;
  } catch (cause) {
    error = cause instanceof Error ? cause.message : String(cause);
    return false;
  } finally {
    saving = false;
  }
}

async function editEraName(editing: boolean) {
  if (creatingEra) return;
  eraName = editing ? "" : null;
  error = "";
  await tick();
  (editing ? eraInput : addEraButton)?.focus();
}

async function addEra() {
  const name = eraName?.trim();
  if (!name || creatingEra) return;
  const token = loadToken;
  creatingEra = true;
  error = "";
  try {
    const created = await context.entities.create({
      name,
      type: "daena.timeline:era",
      relationships: { calendar: [entityId] },
    });
    if (token !== loadToken) return;
    eraName = null;
    eras = [...eras, { id: created.id, name: created.name }].sort((left, right) => left.name.localeCompare(right.name));
    onEraCreated?.(created);
  } catch (cause) {
    if (token !== loadToken) return;
    error = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (token === loadToken) creatingEra = false;
  }
}

function openModal() {
  draft = normalizeCalendarDefinition(JSON.parse(JSON.stringify(saved)));
  initialDraft = JSON.stringify(draft);
  open = true;
}

function showModal(node: HTMLDialogElement) {
  node.showModal();
  return () => node.close();
}

export async function requestClose() {
  if (!open) return true;
  if (saving || deciding) return false;
  hideHelp();
  if (JSON.stringify(draft) !== initialDraft) {
    deciding = true;
    try {
      const choice = await askLeave(errors.length === 0);
      if (choice === "save") return await persist();
      if (choice !== "discard") return false;
    } finally {
      deciding = false;
    }
  }
  draft = saved;
  open = false;
  return true;
}

function placeHelp() {
  if (!helpTrigger || !helpBox) return;
  const margin = 12;
  const gap = 8;
  const anchor = helpTrigger.getBoundingClientRect();
  const panel = helpBox.getBoundingClientRect();
  const left = Math.min(
    Math.max(margin, anchor.right - panel.width),
    Math.max(margin, window.innerWidth - panel.width - margin),
  );
  const below = anchor.bottom + gap;
  const top =
    below + panel.height <= window.innerHeight - margin ? below : Math.max(margin, anchor.top - gap - panel.height);
  helpStyle = `left:${left}px;top:${top}px;max-height:${Math.max(160, window.innerHeight - top - margin)}px`;
}

async function showHelp() {
  if (helpHideTimer) {
    clearTimeout(helpHideTimer);
    helpHideTimer = undefined;
  }
  if (helpOpen) {
    placeHelp();
    return;
  }
  helpStyle = "";
  helpOpen = true;
  await tick();
  placeHelp();
}

function scheduleHideHelp() {
  if (helpHideTimer) clearTimeout(helpHideTimer);
  helpHideTimer = setTimeout(() => {
    helpOpen = false;
    helpStyle = "";
    helpHideTimer = undefined;
  }, 150);
}

function hideHelp() {
  if (helpHideTimer) {
    clearTimeout(helpHideTimer);
    helpHideTimer = undefined;
  }
  helpOpen = false;
  helpStyle = "";
}

function setDraft(next: CalendarDefinition) {
  draft = next;
}

let body = $state<HTMLDivElement>();
let announcement = $state("");

function jump(section: string) {
  const heading = body?.querySelector<HTMLElement>('[data-section="' + section + '"]');
  heading?.focus({ preventScroll: true });
  heading?.scrollIntoView({ block: "start" });
}

async function editUnit(list: "months" | "weekdays", index: number, delta: number, button: HTMLButtonElement) {
  const units = draft[list];
  const next = index + delta;
  if (next < 0 || next >= units.length) return;
  const name = units[index].name;
  announcement = "";
  if (list === "months") {
    const months = delta ? move(draft.months, index, delta) : draft.months.filter((_, i) => i !== index);
    setDraft({ ...draft, months });
  } else {
    const weekdays = delta ? move(draft.weekdays, index, delta) : draft.weekdays.filter((_, i) => i !== index);
    setDraft({ ...draft, weekdays });
  }
  await tick();
  if (!body) return;
  if (delta) {
    button.focus();
    button.scrollIntoView({ block: "nearest" });
    announcement = $pluginText("{0}, position {1} of {2}", { 0: name, 1: next + 1, 2: units.length });
  } else {
    const fields = body.querySelectorAll<HTMLInputElement>("." + list + " li > input:first-child");
    const field = fields[index] ?? fields[index - 1];
    if (field) field.focus();
    else jump(list);
  }
}

function addMonth() {
  const month: CalendarMonth = { id: newId("month"), name: `Month ${draft.months.length + 1}`, days: 30 };
  setDraft({ ...draft, months: [...draft.months, month] });
}

function addWeekday() {
  const weekday: CalendarNamedUnit = { id: newId("weekday"), name: `Day ${draft.weekdays.length + 1}` };
  setDraft({ ...draft, weekdays: [...draft.weekdays, weekday] });
}

function addSeason() {
  const season: CalendarSeason = {
    id: newId("season"),
    name: `Season ${draft.seasons.length + 1}`,
    startMonth: 1,
    startDay: 1,
    endMonth: Math.max(1, draft.months.length),
    endDay: 1,
  };
  setDraft({ ...draft, seasons: [...draft.seasons, season] });
}

function move<T>(list: T[], index: number, delta: number): T[] {
  const next = index + delta;
  if (next < 0 || next >= list.length) return list;
  const copy = [...list];
  const [item] = copy.splice(index, 1);
  copy.splice(next, 0, item);
  return copy;
}

function integerField(raw: string, fallback: number, min = 1) {
  const parsed = Number(raw);
  return Number.isInteger(parsed) ? Math.max(min, parsed) : fallback;
}

function setEpoch(part: "year" | "month" | "day", raw: string) {
  const epoch = draft.epoch ?? { year: 1, month: 1, day: 1 };
  const next = { year: epoch.year, month: epoch.month ?? 1, day: epoch.day ?? 1 };
  next[part] = integerField(raw, next[part], part === "year" ? Number.MIN_SAFE_INTEGER : 1);
  setDraft({ ...draft, epoch: next });
}

$effect(() => {
  void entityId;
  eraName = null;
  creatingEra = false;
  eras = [];
  open = false;
  hideHelp();
  untrack(() => void load());
  return () => {
    loadToken++;
  };
});

$effect(() => {
  if (!helpOpen) return;
  const reposition = () => placeHelp();
  window.addEventListener("resize", reposition);
  window.addEventListener("scroll", reposition, true);
  return () => {
    window.removeEventListener("resize", reposition);
    window.removeEventListener("scroll", reposition, true);
  };
});
</script>

{#snippet unitActions(list: "months" | "weekdays", index: number)}
  {@const name = draft[list][index].name || String(index + 1)}
  <div class="unit-actions">
    {#each [-1, 1, 0] as delta}
      {@const label = $pluginText(delta === -1 ? "Move {0} up" : delta ? "Move {0} down" : "Remove {0}", { 0: name })}
      <button
        type="button"
        title={label}
        aria-label={label}
        aria-disabled={index + delta < 0 || index + delta >= draft[list].length}
        onclick={(event) => void editUnit(list, index, delta, event.currentTarget)}>
        <span aria-hidden="true">{delta === -1 ? "↑" : delta ? "↓" : "×"}</span>
      </button>
    {/each}
  </div>
{/snippet}

<section class="calendar-summary" aria-label={$pluginText("Calendar structure")}>
  <div class="calendar-summary-head">
    <h3>{$pluginText("Calendar")}</h3>
    {#if loadFailed}
      <button type="button" onclick={() => void load()}>{$pluginText("Retry")}</button>
    {:else}
      <button type="button" disabled={loading} onclick={openModal}>{$pluginText("Configure calendar")}</button>
    {/if}
  </div>
  <p>{calendarSummary(saved, $pluginText)}</p>
  <p>{epochSummary(saved, $pluginText)}</p>
  <div class="calendar-era-list">
    <div class="calendar-group-head">
      <h4>{$pluginText("Historical eras")}</h4>
      {#if eraName === null}
        <button
          type="button"
          bind:this={addEraButton}
          disabled={loading || loadFailed}
          onclick={() => void editEraName(true)}>
          {$pluginText("Add era")}
        </button>
      {/if}
    </div>
    {#if eraName !== null}
      <form
        class="era-form"
        onsubmit={(event) => {
          event.preventDefault();
          void addEra();
        }}>
        <label>
          {$pluginText("Era name")}
          <input
            bind:this={eraInput}
            bind:value={eraName}
            required
            disabled={creatingEra}
            onkeydown={(event) => {
              if (event.key !== "Escape" || event.isComposing) return;
              event.preventDefault();
              event.stopPropagation();
              void editEraName(false);
            }} />
        </label>
        <button type="button" disabled={creatingEra} onclick={() => void editEraName(false)}
          >{$pluginText("Cancel")}</button>
        <button type="submit" class="primary" disabled={creatingEra || !eraName.trim()}
          >{$pluginText("Create era")}</button>
      </form>
    {/if}
    {#if eras.length === 0 && eraName === null}<p class="calendar-note">
        {$pluginText("No eras use this calendar yet.")}
      </p>
    {:else if eras.length}
      <ul>
        {#each eras as era}
          <li>
            {#if onOpenEra}<button type="button" class="calendar-era-link" onclick={() => onOpenEra(era.id)}
                >{era.name}</button
              >{:else}<span>{era.name}</span>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if error && !open}<p class="calendar-error" role="alert">{error}</p>{/if}
</section>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <dialog
    class="calendar-backdrop"
    aria-labelledby="calendar-modal-title"
    {@attach showModal}
    oncancel={(event) => {
      event.preventDefault();
      if (helpOpen) hideHelp();
      else void requestClose();
    }}
    onpointerdown={(event) => (backdropPressed = event.target === event.currentTarget)}
    onclick={(event) => {
      if (backdropPressed && event.target === event.currentTarget) void requestClose();
      backdropPressed = false;
    }}>
    <div class="calendar-modal" inert={saving}>
      <div class="calendar-modal-heading">
        <div>
          <span>{$pluginText("TIMELINE")}</span>
          <strong id="calendar-modal-title">{$pluginText("Configure calendar")}</strong>
        </div>
        <button
          type="button"
          class="calendar-close"
          aria-label={$pluginText("Close calendar configuration")}
          onclick={() => void requestClose()}>×</button>
      </div>
      <nav aria-label={$pluginText("Calendar structure")}>
        {#each ["Year", "Months", "Epoch", "Display", "Weekdays", "Seasons"] as part}
          <button type="button" onclick={() => jump(part.toLowerCase())}>{$pluginText(part)}</button>
        {/each}
      </nav>
      <span class="announcement" role="status">{announcement}</span>
      <div class="calendar-modal-body" bind:this={body}>
        {#if error}<p class="calendar-error" role="alert">{error}</p>{/if}
        {#each issues as issue}
          <p class={issue.level === "error" ? "calendar-error" : "calendar-note"}>{issue.message}</p>
        {/each}

        <section>
          <div class="calendar-group-head">
            <h4 tabindex="-1" data-section="year">{$pluginText("Year")}</h4>
            <small
              >{yearLength
                ? $pluginText(yearLength === 1 ? "{count} day" : "{count} days", { count: yearLength })
                : $pluginText("Add months to compute the year length")}</small>
          </div>
          <div class="calendar-presets">
            {#each YEAR_PRESETS as preset}
              <button
                type="button"
                class:selected={activePreset === preset.id}
                onclick={() => setDraft(applyYearPreset(preset.id as YearPresetId, draft))}>
                <strong>{$pluginText(preset.name)}</strong>
                <small>{$pluginText(preset.description)}</small>
              </button>
            {/each}
          </div>
        </section>
        <section>
          <div class="calendar-group-head">
            <h4 tabindex="-1" data-section="months">{$pluginText("Months")}</h4>
            <button type="button" onclick={addMonth}>{$pluginText("Add month")}</button>
          </div>
          {#if draft.months.length === 0}
            <p class="calendar-note">
              {$pluginText("No months yet. Choose a preset or add months to define the year.")}
            </p>
          {:else}
            <ol class="months" style:--month-rows={Math.ceil(draft.months.length / 2)}>
              {#each draft.months as month, index (month.id)}
                <li>
                  <input
                    aria-label={$pluginText("Month {0} name", { 0: String(index + 1) })}
                    value={month.name}
                    oninput={(event) => {
                      const months = draft.months.map((item, itemIndex) =>
                        itemIndex === index ? { ...item, name: event.currentTarget.value } : item,
                      );
                      setDraft({ ...draft, months });
                    }} />
                  <input
                    aria-label={$pluginText("{0} days", { 0: String(month.name) })}
                    type="number"
                    min="1"
                    value={month.days}
                    onchange={(event) => {
                      const days = integerField(event.currentTarget.value, month.days);
                      const months = draft.months.map((item, itemIndex) =>
                        itemIndex === index ? { ...item, days } : item,
                      );
                      setDraft({ ...draft, months });
                    }} />
                  <span class="unit">{$pluginText("days")}</span>
                  {@render unitActions("months", index)}
                </li>
              {/each}
            </ol>
          {/if}
        </section>

        <section>
          <h4 tabindex="-1" data-section="epoch">{$pluginText("Epoch")}</h4>
          <p class="calendar-note">
            {$pluginText("Year numbering and the Gregorian timeline day that counts as the first day of that year.")}
          </p>
          <div class="calendar-grid">
            <label>
              {$pluginText("First year number")}
              <input
                type="number"
                value={draft.startingYear ?? 1}
                onchange={(event) =>
                  setDraft({
                    ...draft,
                    startingYear: integerField(event.currentTarget.value, 1, Number.MIN_SAFE_INTEGER),
                  })} />
            </label>
            <label>
              {$pluginText("Gregorian year")}
              <input
                type="number"
                value={draft.epoch?.year ?? 1}
                onchange={(event) => setEpoch("year", event.currentTarget.value)} />
            </label>
            <label>
              {$pluginText("Month")}
              <input
                type="number"
                min="1"
                max="12"
                value={draft.epoch?.month ?? 1}
                onchange={(event) => setEpoch("month", event.currentTarget.value)} />
            </label>
            <label>
              {$pluginText("Day")}
              <input
                type="number"
                min="1"
                max="31"
                value={draft.epoch?.day ?? 1}
                onchange={(event) => setEpoch("day", event.currentTarget.value)} />
            </label>
          </div>
        </section>

        <section>
          <h4 tabindex="-1" data-section="display">{$pluginText("Year labels")}</h4>
          <p class="calendar-note">
            {$pluginText("Control whether dates can be before the first year and how year suffixes are labeled.")}
          </p>
          <label class="calendar-checkbox"
            ><input
              type="checkbox"
              checked={draft.allowNegativeYears ?? false}
              onchange={(event) => {
                const allowNegativeYears = (event.currentTarget as HTMLInputElement).checked;
                if (allowNegativeYears) setDraft({ ...draft, allowNegativeYears: true });
                else {
                  const next = { ...draft } as CalendarDefinition;
                  delete next.allowNegativeYears;
                  if (next.eraLabels) delete next.eraLabels;
                  setDraft(next);
                }
              }} />
            {$pluginText("Allow years before the first year")}</label>
          {#if draft.allowNegativeYears}
            <div class="calendar-grid">
              <label>
                {$pluginText("Label for years before epoch")}
                <input
                  value={draft.eraLabels?.bce ?? ""}
                  oninput={(event) => {
                    const bce = (event.currentTarget as HTMLInputElement).value.trim();
                    const ce = draft.eraLabels?.ce;
                    const eraLabels = bce || ce ? { ...(bce ? { bce } : {}), ...(ce ? { ce } : {}) } : undefined;
                    if (eraLabels) setDraft({ ...draft, eraLabels });
                    else {
                      const next = { ...draft } as CalendarDefinition;
                      delete next.eraLabels;
                      setDraft(next);
                    }
                  }} />
              </label>
              <label>
                {$pluginText("Label for years after epoch (optional)")}
                <input
                  value={draft.eraLabels?.ce ?? ""}
                  oninput={(event) => {
                    const ce = (event.currentTarget as HTMLInputElement).value.trim();
                    const bce = draft.eraLabels?.bce;
                    const eraLabels = bce || ce ? { ...(bce ? { bce } : {}), ...(ce ? { ce } : {}) } : undefined;
                    if (eraLabels) setDraft({ ...draft, eraLabels });
                    else {
                      const next = { ...draft } as CalendarDefinition;
                      delete next.eraLabels;
                      setDraft(next);
                    }
                  }} />
              </label>
            </div>
          {/if}
        </section>

        <section>
          <div class="calendar-group-head">
            <h4>{$pluginText("Date display")}</h4>
            <div class="calendar-format-help">
              <button
                type="button"
                class="calendar-help"
                bind:this={helpTrigger}
                aria-label={$pluginText("Date format guide")}
                aria-describedby={helpOpen ? "calendar-format-help" : undefined}
                onmouseenter={() => void showHelp()}
                onmouseleave={scheduleHideHelp}
                onfocus={() => void showHelp()}
                onblur={scheduleHideHelp}>
                ?
              </button>
            </div>
          </div>
          <div class="calendar-presets">
            {#each DATE_FORMAT_PRESETS as preset}
              <button
                type="button"
                class:selected={(draft.dateFormat || DEFAULT_DATE_FORMAT) === preset.pattern}
                onclick={() => setDraft({ ...draft, dateFormat: preset.pattern })}>
                <strong>{$pluginText(preset.label)}</strong>
              </button>
            {/each}
          </div>
          <label class="calendar-format">
            {$pluginText("Format")}
            <input
              value={draft.dateFormat ?? DEFAULT_DATE_FORMAT}
              placeholder={$pluginText("D MMMM YYYY")}
              oninput={(event) => setDraft({ ...draft, dateFormat: event.currentTarget.value })} />
          </label>
        </section>

        <section>
          <div class="calendar-group-head">
            <h4 tabindex="-1" data-section="weekdays">{$pluginText("Weekdays")}</h4>
            <button type="button" onclick={addWeekday}>{$pluginText("Add weekday")}</button>
          </div>
          {#if draft.weekdays.length === 0}
            <p class="calendar-note">{$pluginText("No week. Dates omit weekday names.")}</p>
          {:else}
            <ol class="weekdays">
              {#each draft.weekdays as weekday, index (weekday.id)}
                <li>
                  <input
                    aria-label={$pluginText("Weekday {0} name", { 0: String(index + 1) })}
                    value={weekday.name}
                    oninput={(event) => {
                      const weekdays = draft.weekdays.map((item, itemIndex) =>
                        itemIndex === index ? { ...item, name: event.currentTarget.value } : item,
                      );
                      setDraft({ ...draft, weekdays });
                    }} />
                  {@render unitActions("weekdays", index)}
                </li>
              {/each}
            </ol>
          {/if}
        </section>

        <section>
          <div class="calendar-group-head">
            <h4 tabindex="-1" data-section="seasons">{$pluginText("Seasons")}</h4>
            <button type="button" onclick={addSeason}>{$pluginText("Add season")}</button>
          </div>
          {#if draft.seasons.length === 0}
            <p class="calendar-note">{$pluginText("No seasons. They can span months independently.")}</p>
          {:else}
            <ol>
              {#each draft.seasons as season, index (season.id)}
                <li class="calendar-season">
                  <input
                    aria-label={$pluginText("Season {0} name", { 0: String(index + 1) })}
                    value={season.name}
                    oninput={(event) => {
                      const seasons = draft.seasons.map((item, itemIndex) =>
                        itemIndex === index ? { ...item, name: event.currentTarget.value } : item,
                      );
                      setDraft({ ...draft, seasons });
                    }} />
                  <label
                    >{$pluginText("From month")}<input
                      type="number"
                      min="1"
                      value={season.startMonth}
                      onchange={(event) => {
                        const startMonth = integerField(event.currentTarget.value, season.startMonth);
                        setDraft({
                          ...draft,
                          seasons: draft.seasons.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, startMonth } : item,
                          ),
                        });
                      }} /></label>
                  <label
                    >{$pluginText("Day")}<input
                      type="number"
                      min="1"
                      value={season.startDay}
                      onchange={(event) => {
                        const startDay = integerField(event.currentTarget.value, season.startDay);
                        setDraft({
                          ...draft,
                          seasons: draft.seasons.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, startDay } : item,
                          ),
                        });
                      }} /></label>
                  <label
                    >{$pluginText("To month")}<input
                      type="number"
                      min="1"
                      value={season.endMonth}
                      onchange={(event) => {
                        const endMonth = integerField(event.currentTarget.value, season.endMonth);
                        setDraft({
                          ...draft,
                          seasons: draft.seasons.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, endMonth } : item,
                          ),
                        });
                      }} /></label>
                  <label
                    >{$pluginText("Day")}<input
                      type="number"
                      min="1"
                      value={season.endDay}
                      onchange={(event) => {
                        const endDay = integerField(event.currentTarget.value, season.endDay);
                        setDraft({
                          ...draft,
                          seasons: draft.seasons.map((item, itemIndex) =>
                            itemIndex === index ? { ...item, endDay } : item,
                          ),
                        });
                      }} /></label>
                  <button
                    type="button"
                    onclick={() =>
                      setDraft({ ...draft, seasons: draft.seasons.filter((_, itemIndex) => itemIndex !== index) })}
                    >{$pluginText("Remove")}</button>
                </li>
              {/each}
            </ol>
          {/if}
        </section>
      </div>
      <div class="calendar-modal-actions">
        <p class="calendar-preview"><span>{$pluginText("Preview")}</span> {preview}</p>
        <button type="button" onclick={() => void requestClose()}>{$pluginText("Cancel")}</button>
        <button type="button" class="primary" disabled={saving || errors.length > 0} onclick={() => void persist()}>
          {saving ? $pluginText("Saving…") : $pluginText("Save")}
        </button>
      </div>
    </div>
    {#if helpOpen}
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <div
        id="calendar-format-help"
        role="tooltip"
        class="calendar-help-box"
        bind:this={helpBox}
        style={helpStyle}
        onclick={(event: MouseEvent) => event.stopPropagation()}
        onmouseenter={() => void showHelp()}
        onmouseleave={scheduleHideHelp}>
        <p>
          {$pluginText("Write a pattern with these tokens. Spaces, slashes, dashes, and commas stay as you type them.")}
        </p>
        <p>
          {$pluginText(
            "If a date has no month, day, weekday, or season, that token is dropped and leftover punctuation is cleaned up.",
          )}
        </p>
        <dl>
          {#each DATE_FORMAT_GUIDE as item}
            <div>
              <dt><code>{item.token}</code></dt>
              <dd>{$pluginText(item.meaning)}</dd>
            </div>
          {/each}
        </dl>
      </div>
    {/if}
  </dialog>
{/if}

<style>
.calendar-summary,
.calendar-modal-body {
  display: grid;
  gap: 10px;
}
.calendar-summary {
  padding: 4px 0 8px;
}
.calendar-summary-head,
.calendar-group-head,
.calendar-modal-heading,
.calendar-modal-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.calendar-era-list {
  display: grid;
  gap: 6px;
  margin-top: 4px;
}
.era-form {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 8px;
}
.era-form label {
  display: grid;
  flex: 1 1 100%;
  gap: 4px;
  min-width: 0;
  color: var(--secondary-ink);
  font: var(--type-control);
}
.era-form input,
.calendar-summary button {
  min-height: var(--control-min-height, 36px);
}
.calendar-era-list ul {
  display: grid;
  gap: 4px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.calendar-era-link {
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--accent-dark);
  cursor: pointer;
  text-align: left;
}
.calendar-summary h3,
.calendar-summary h4,
.calendar-modal-body h4 {
  margin: 0;
  color: var(--ink);
  font:
    650 12px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.calendar-summary p,
.calendar-note {
  margin: 0;
  color: var(--ink-muted);
  font:
    12px/1.45 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.calendar-error {
  margin: 0;
  color: var(--danger);
  font:
    12px/1.45 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.calendar-backdrop {
  position: fixed;
  inset: 0;
  margin: 0;
  border: 0;
  width: 100%;
  height: 100%;
  max-width: none;
  max-height: none;
  box-sizing: border-box;
  color: var(--ink);
  background: transparent;
  display: grid;
  place-items: center;
  padding: 20px;
}
.calendar-backdrop::backdrop {
  background: var(--modal-scrim);
}
.calendar-modal {
  display: flex;
  flex-direction: column;
  container: calendar-editor / inline-size;
  width: min(860px, 100%);
  max-height: min(760px, calc(100vh - 40px));
  overflow: hidden;
  border: 1px solid var(--theme-warning-border, #e3d9ca);
  border-radius: 14px;
  background: var(--surface);
  box-shadow: 0 22px 70px rgba(37, 37, 31, 0.2);
}
.calendar-modal-heading {
  align-items: flex-start;
  padding: 22px 24px 16px;
  border-bottom: 1px solid var(--theme-warning-border, #efe7db);
}
.calendar-modal-heading span {
  color: var(--ink-muted);
  font:
    700 10px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
  letter-spacing: 0.06em;
}
.calendar-modal-heading strong {
  display: block;
  margin-top: 4px;
  font:
    500 24px/1.15 Georgia,
    serif;
}
.calendar-modal-body {
  gap: 18px;
  overflow: auto;
  padding: 18px 24px;
}
.calendar-modal-body section {
  display: grid;
  gap: 10px;
}
.calendar-presets {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  gap: 8px;
}
.calendar-presets button {
  display: grid;
  gap: 4px;
  padding: 10px;
  text-align: left;
}
.calendar-presets button.selected,
.calendar-presets button:hover {
  border-color: var(--accent);
}
.calendar-presets small {
  color: var(--ink-muted);
  font-weight: 500;
}
.calendar-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}
.calendar-grid label,
.calendar-format,
.calendar-season label {
  display: grid;
  gap: 4px;
  color: var(--ink-muted);
  font:
    600 10px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.calendar-checkbox {
  display: flex;
  align-items: center;
  gap: 8px;
  color: var(--theme-neutral-text, #302c26);
  font:
    600 12px Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
  cursor: pointer;
}
.calendar-checkbox input[type="checkbox"] {
  width: 16px;
  height: 16px;
  flex: none;
  accent-color: var(--accent-dark);
  cursor: pointer;
}
.calendar-format-help {
  position: relative;
}
.calendar-help {
  width: 28px;
  height: 28px;
  padding: 0;
  border-radius: 999px;
  font:
    650 14px Georgia,
    serif;
  line-height: 1;
}
.calendar-help-box {
  display: grid;
  gap: 8px;
  position: fixed;
  z-index: 6;
  width: min(340px, calc(100vw - 80px));
  overflow: auto;
  padding: 12px 14px;
  border: 1px solid var(--theme-warning-border, #e3d9ca);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 12px 32px rgba(37, 37, 31, 0.16);
  color: var(--theme-neutral-text, #302c26);
  font:
    12px/1.45 Inter,
    ui-sans-serif,
    system-ui,
    sans-serif;
}
.calendar-help-box[style=""] {
  visibility: hidden;
}
.calendar-help-box p {
  margin: 0;
  color: var(--ink-muted);
}
.calendar-help-box dl {
  display: grid;
  gap: 6px;
  margin: 0;
}
.calendar-help-box dl div {
  display: grid;
  grid-template-columns: 4.5rem 1fr;
  gap: 8px;
  align-items: start;
}
.calendar-help-box dt {
  margin: 0;
}
.calendar-help-box code {
  color: var(--accent);
  font:
    650 12px ui-monospace,
    SFMono-Regular,
    Menlo,
    monospace;
}
.calendar-help-box dd {
  margin: 0;
  color: var(--theme-neutral-text, #302c26);
}
.calendar-preview {
  flex: 1;
  min-width: 0;
  max-height: 3em;
  overflow: auto;
  overflow-wrap: anywhere;
  margin: 0;
  font: var(--type-control);
}
.calendar-preview span,
.unit {
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.calendar-preview span {
  margin-inline-end: 6px;
}
.announcement {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
.calendar-modal nav {
  display: flex;
  flex-shrink: 0;
  overflow-x: auto;
  padding: 6px 16px;
  border-bottom: 1px solid var(--line);
}
.calendar-modal-body h4 {
  scroll-margin-top: 16px;
  font: var(--type-row);
  font-weight: 650;
}
.calendar-modal-body ol {
  display: grid;
  gap: 6px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.calendar-modal-body li {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 6px;
  align-items: center;
}
.calendar-modal-body .months li {
  grid-template-columns: minmax(0, 1fr) 72px max-content auto;
}
.unit-actions {
  display: flex;
}
@container calendar-editor (min-width: 760px) {
  .calendar-modal-body .months {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-template-rows: repeat(var(--month-rows), auto);
    grid-auto-flow: column;
    column-gap: 20px;
  }
  .calendar-modal-body .months li {
    grid-template-columns: minmax(0, 1fr) 62px max-content auto;
  }
}
.calendar-modal-body .calendar-season {
  grid-template-columns: minmax(0, 1fr);
}
.era-form input,
.calendar-modal input,
.calendar-modal button,
.calendar-summary button {
  border: 1px solid var(--line-strong);
  border-radius: var(--control-radius);
  min-height: var(--control-min-height);
  background: var(--surface);
  color: var(--ink);
  font: var(--type-control);
}
.era-form input,
.calendar-modal input {
  min-width: 0;
  padding: 6px 8px;
}
.calendar-modal button,
.calendar-summary button {
  padding: 6px 9px;
  cursor: pointer;
}
.era-form input,
.calendar-summary button {
  font: var(--type-control);
  border-color: var(--control-border);
}
.era-form .primary {
  background: var(--action-bg);
  border-color: var(--action-bg);
  color: var(--action-ink);
}
.calendar-summary button:disabled,
.calendar-modal button:disabled {
  opacity: 0.45;
  cursor: default;
}
.calendar-close {
  width: 30px;
  height: 30px;
  border: 0;
  background: var(--surface-warm);
  font-size: 20px;
}
.calendar-modal-actions {
  justify-content: flex-end;
  padding: 14px 24px 18px;
  border-top: 1px solid var(--theme-warning-border, #efe7db);
}
.calendar-modal-actions .primary {
  border-color: var(--action-bg);
  background: var(--action-bg);
  color: var(--action-ink);
}
.calendar-modal nav button,
.calendar-modal .unit-actions button {
  color: var(--secondary-ink);
  border-color: transparent;
  background: transparent;
  white-space: nowrap;
}
.calendar-modal .unit-actions button {
  width: var(--control-min-height);
  padding: 0;
  font-size: 18px;
}
.calendar-modal nav button:hover,
.calendar-modal .unit-actions button[aria-disabled="false"]:hover {
  background: var(--selection-bg);
  color: var(--link-ink);
}
.calendar-modal .unit-actions button[aria-disabled="true"] {
  opacity: 0.45;
  cursor: default;
}
@container calendar-editor (max-width: 640px) {
  .calendar-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .calendar-modal-heading,
  .calendar-modal-actions,
  .calendar-modal-body {
    padding: 12px;
  }
  .calendar-modal nav {
    padding-inline: 4px;
  }
}
@container calendar-editor (max-width: 440px) {
  .calendar-modal-body .months li {
    grid-template-columns: minmax(0, 1fr) 62px auto;
  }
  .unit {
    display: none;
  }
  .calendar-preview {
    flex-basis: 100%;
  }
  .calendar-modal-actions {
    flex-wrap: wrap;
  }
}
</style>
