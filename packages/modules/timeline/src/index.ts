import { appendMapAction } from "../../map-action.ts";
import { get } from "svelte/store";
import { manifestText } from "../../projection-labels.ts";
import { translatePluginText as t } from "../../plugin-i18n.ts";
import type { Timeline, DataGroup, DataItem, TimelineOptions } from "vis-timeline";
import { buildTypeLabelMap, resolveEntityTypeLabel, type FieldRecord } from "../../../module-api/src/index";
import { type TimelineProjectionSource } from "./projection-source";
import { isSentinelDateValue, parseCalendarDate } from "./calendar-date";
import { attachRuler } from "./ruler";
import { type CalendarDefinition } from "./calendar";
import { buildFieldContributions, discoverTimelineFieldSpecs, timelineDateAnchor } from "./projection";
import { belongsToEraScope, resolveChronologyCalendarDefinition } from "./era-scope";
import {
  type CalendarOption,
  type LoadedTimelineEntry,
  type TimelineEvent,
  type TimelineGroupId,
  type TimelineSourceSnapshot,
  type UndatedEvent,
  contextLabel,
  eraAtTime,
  eraEnd,
  eventYear,
  formatAxisDate,
  formatMinorTick,
  singlePointWindow,
  groupForEvent,
  layerLabel,
  loadCalendarOptions,
  matchesTimelineQuery,
  physicalOffset,
  chronologyCount,
  rangeLabel,
  relativeOffsetLabel,
} from "./event-utils";

function createTimelineStyles(): HTMLStyleElement {
  const style = document.createElement("style");
  style.textContent = `
    .timeline-shell button:focus-visible { outline: 2px solid var(--link-ink); outline-offset: 1px; }
    .timeline-shell { container: chronology / inline-size; display: grid; grid-template-columns: minmax(0, 1fr); gap: 0; background: var(--surface); }
    .timeline-toolbar { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: space-between; gap: 12px; padding: 10px 14px; border-bottom: 1px solid var(--line); background: var(--surface); }
    .timeline-toolbar-controls { display: flex; align-items: flex-end; flex: 1; flex-wrap: wrap; gap: 8px; }
    .timeline-toolbar-actions { display: flex; align-items: center; gap: 5px; }
    .timeline-toolbar button { min-height: var(--control-min-height, 36px); border: 1px solid var(--control-border); border-radius: 6px; padding: 7px 9px; background: var(--surface); color: var(--secondary-ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-toolbar button:hover, .timeline-toolbar button:focus-visible { border-color: var(--accent); color: var(--link-ink); }
    .timeline-filter-field { display: grid; min-width: 0; max-width: 100%; gap: 3px; color: var(--secondary-ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .045em; }
    .timeline-filter-field input, .timeline-filter-field select { height: var(--control-min-height, 36px); max-width: 100%; border: 1px solid var(--control-border); border-radius: 6px; padding: 0 9px; background: var(--surface); color: var(--ink); font: 500 12px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: 0; text-transform: none; }
    .timeline-filter-field input:focus-visible, .timeline-filter-field select:focus-visible { border-color: var(--accent); box-shadow: 0 0 0 2px rgba(180, 119, 63, .12); }
    .timeline-toolbar > label { flex: 1 1 130px; max-width: 300px; }
    .timeline-search { width: 100%; min-width: 0; }
    .timeline-toolbar-controls { padding: 8px 14px; }
    .timeline-toolbar-actions { flex-wrap: wrap; }
    .timeline-toolbar [aria-expanded=true] { background: var(--selection-bg); color: var(--ink); }
    .timeline-toolbar [hidden], .timeline-shell [hidden] { display: none; }
    .timeline-scope, .timeline-calendar, .timeline-type-filter { min-width: 120px; }
    .timeline-layerbar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--line); background: var(--canvas); }
    .timeline-layer-chips, .timeline-legend { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
    .timeline-layer-chip { display: inline-flex; align-items: center; gap: 6px; border: 1px solid var(--control-border); border-radius: 999px; padding: 5px 9px; background: var(--surface); color: var(--ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-layer-chip[aria-pressed="true"] { border-color: var(--link-ink); background: var(--canvas); color: var(--link-ink); }
    .timeline-layer-count { min-width: 17px; border-radius: 999px; padding: 1px 5px; background: rgba(48, 44, 38, .08); text-align: center; font-size: 12px; }
    .timeline-legend { color: var(--secondary-ink); gap: 14px; font: 13px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-legend-item { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; }
    .timeline-legend-dot { width: 7px; height: 7px; border: 2px solid var(--link-ink); border-radius: 50%; background: var(--surface); }
    .timeline-legend-range { width: 18px; height: 6px; border: 1px solid var(--link-ink); border-radius: 999px; background: var(--selection-bg); }
    .timeline-legend-approx { width: 18px; height: 6px; border: 1px dashed var(--secondary-ink); border-radius: 2px; }
    .timeline-workspace { display: grid; grid-template-columns: var(--timeline-outline-width, 300px) 8px minmax(360px, 1fr) minmax(220px, 270px); min-height: 420px; }
    .timeline-outline { overflow: auto; max-height: min(62vh, 620px); padding: 10px; border-right: 1px solid var(--line); background: var(--surface); }
    .timeline-outline-resize { cursor: col-resize; background: var(--canvas); touch-action: none; }
    .timeline-outline-resize:hover, .timeline-outline-resize:focus-visible { background: var(--link-ink); }
    .timeline-outline-heading { display: block; margin: 4px 5px 8px; color: var(--secondary-ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .04em; }
    .timeline-outline-year { margin: 12px 5px 5px; color: var(--secondary-ink); font: 600 12px var(--font-display, Georgia, serif); }
    .timeline-event-card { display: grid; width: 100%; gap: 4px; margin: 2px 0; padding: 8px 9px; border: 1px solid transparent; border-radius: 8px; background: transparent; color: inherit; text-align: left; cursor: pointer; }
    .timeline-event-card:hover, .timeline-event-card:focus-visible, .timeline-event-card.is-selected { border-color: var(--control-border); background: var(--canvas); }
    .timeline-event-card strong { color: var(--ink); font: 600 14px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-event-card small { color: var(--secondary-ink); font: 12px/1.35 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-card-meta { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
    .timeline-card-kind { border-radius: 999px; padding: 2px 5px; background: var(--canvas); color: var(--ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .025em; }
    .timeline-canvas { position: relative; isolation: isolate; overflow: hidden; min-width: 0; height: min(62vh, 620px); min-height: 420px; background: var(--surface); }
    .timeline-canvas .vis-timeline { border: 0; background: transparent; }
    .timeline-canvas .vis-panel, .timeline-canvas .vis-time-axis .vis-grid { border-color: var(--line); }
    .timeline-canvas .vis-time-axis .vis-text { color: var(--secondary-ink); font: 12px/1.5 system-ui, sans-serif; }
    .timeline-canvas.custom-ruler .vis-time-axis { visibility: hidden; }
    .calendar-ruler { position: absolute; inset: 0 0 auto; pointer-events: none; color: var(--link-ink); font: 500 14px var(--font-display, Georgia, serif); }
    .calendar-ruler :is(strong,span) { position: absolute; top: 0; display: flex; align-items: center; height: 100%; box-sizing: border-box; padding-inline: 7px; white-space: nowrap; }
    .calendar-ruler strong { font: var(--type-control); overflow: hidden; }
    .calendar-ruler b { overflow: hidden; text-overflow: ellipsis; font-weight: inherit; }
    .calendar-ruler span { border-left: 1px solid var(--line); }
    .calendar-ruler span::after { content: ""; position: absolute; top: 100%; left: -1px; height: var(--grid-height); border-left: 1px solid var(--line); z-index: -1; }
    .timeline-canvas .vis-item { color: var(--ink); border: 0; border-radius: 3px; background: var(--selection-bg); font: 600 13px/1.4 system-ui, sans-serif; }
    .timeline-canvas .vis-item.vis-range { border-inline-start: 2px solid var(--link-ink); }
    .timeline-canvas .vis-item.vis-point { color: var(--link-ink); background: var(--surface); }
    .timeline-canvas .vis-item.vis-point .vis-dot { border: 4px solid var(--accent); }
    .timeline-canvas .vis-item.timeline-dates .vis-dot { transform: rotate(45deg); border-radius: 0; }
    .timeline-canvas .vis-item.vis-background { background: color-mix(in srgb, var(--accent) 9%, transparent); color: var(--secondary-ink); font-size: 12px; }
    .timeline-canvas .vis-item.timeline-lifeline { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--surface)); }
    .timeline-canvas .vis-item.timeline-imprecise { border: 1px dashed currentColor; }
    .timeline-canvas .vis-item.timeline-imprecise .vis-dot { border-width: 1px; width: 6px; height: 6px; background: var(--surface); }
    .timeline-canvas .vis-item.vis-selected { outline: 2px solid var(--link-ink); outline-offset: 1px; }
    /* vis measures overflowing captions for stacking independently of the date span. */
    .timeline-canvas .vis-range .vis-item-overflow { overflow: visible; }
    .timeline-canvas .vis-item:is(.vis-range,.vis-point) .vis-item-content {
      box-sizing: border-box; width: max-content; max-width: 180px !important; min-width: 36px;
      padding: 9px; white-space: normal; overflow-wrap: anywhere; cursor: pointer;
    }
    .timeline-canvas .vis-selected .vis-item-content {
      color: var(--link-ink); text-decoration: underline; text-underline-offset: 3px;
    }
    .timeline-canvas .vis-labelset .vis-label, .timeline-canvas .vis-foreground .vis-group { border-color: var(--line); }
    .timeline-canvas .vis-labelset .vis-label { background: var(--canvas); color: var(--secondary-ink); font: 600 12px/1.4 system-ui, sans-serif; }
    .timeline-canvas .vis-labelset .vis-label .vis-inner { padding: 8px 10px; }
    .timeline-canvas .vis-item.timeline-lifeline .vis-item-content { display: inline-flex; align-items: center; gap: 6px; }
    .timeline-canvas .vis-item.timeline-lifeline .vis-item-content::before, .timeline-canvas .vis-item.timeline-lifeline .vis-item-content::after { content: ""; width: 6px; height: 6px; flex: 0 0 auto; border: 1px solid currentColor; border-radius: 50%; background: var(--surface); }
    .timeline-details { display: grid; align-content: start; gap: 9px; min-height: 55px; padding: 16px; background: var(--surface); color: var(--secondary-ink); font: 14px/1.45 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-inspector { overflow: auto; max-height: min(62vh, 620px); border-left: 1px solid var(--line); }
    .timeline-details strong { color: var(--ink); font: 500 18px/1.15 var(--font-display, Georgia, serif); }
    .timeline-details small { color: var(--secondary-ink); }
    .timeline-inspector-kicker { color: var(--link-ink) !important; font: 700 12px Inter, ui-sans-serif, system-ui, sans-serif !important; letter-spacing: .08em; }
    .timeline-inspector-chip { width: fit-content; border-radius: 999px; padding: 3px 7px; background: var(--canvas); color: var(--ink) !important; font-size: 12px !important; }
    .timeline-inspector-divider { width: 32px; height: 1px; margin: 2px 0; border: 0; background: var(--control-border); }
    .timeline-map-button { width: fit-content; padding: 5px 9px; border: 1px solid var(--control-border); border-radius: 6px; background: var(--surface); color: var(--secondary-ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-map-button:hover, .timeline-map-button:focus-visible { border-color: var(--accent); color: var(--link-ink); }
    .timeline-empty, .timeline-undated, .timeline-error { margin: 0; padding: 28px 18px; color: var(--secondary-ink); font: 12px/1.5 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-undated { padding: 12px 15px; border-top: 1px solid var(--line); background: var(--surface); }
    .timeline-undated-list { display: flex; flex-wrap: wrap; gap: 7px; margin-top: 8px; }
    .timeline-undated-list button { border: 1px solid var(--control-border); border-radius: 999px; padding: 5px 8px; background: var(--surface); color: var(--secondary-ink); font: 600 12px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-undated-list button:hover, .timeline-undated-list button:focus-visible { border-color: var(--accent); color: var(--link-ink); }
    .timeline-event-card.is-selected, .timeline-undated-list button[aria-pressed="true"] {
      background: var(--selection-bg); color: var(--ink); box-shadow: inset 3px 0 var(--link-ink);
    }
    .timeline-error { color: var(--theme-danger-text, #9a4d3f); }
    .timeline-workspace.no-outline { grid-template-columns: minmax(0, 1fr) 270px; }
    .timeline-workspace.no-outline :is(.timeline-outline,.timeline-outline-resize) { display: none; }
    @container chronology (max-width: 1100px) {
      .timeline-workspace { grid-template-columns: min(44%, var(--timeline-outline-width, 270px)) 8px minmax(340px, 1fr); }
      .timeline-workspace.no-outline { grid-template-columns: minmax(0,1fr); }
      .timeline-inspector { grid-column: 1 / -1; max-height: none; border-top: 1px solid var(--line); border-left: 0; }
      .timeline-details { grid-template-columns: minmax(160px, .7fr) minmax(220px, 1.3fr); }
   }
    @container chronology (max-width: 760px) {
      .timeline-toolbar { gap: 6px; padding: 8px 10px; }
      .timeline-toolbar-actions { gap: 4px; }
      .timeline-layerbar { align-items: flex-start; flex-direction: column; }
      .timeline-workspace { grid-template-columns: minmax(0,1fr); min-height: 0; }
      .timeline-outline, .timeline-canvas { grid-area: 1 / 1; height: clamp(280px, 43vh, 420px); min-height: 0; box-sizing: border-box; }
      .timeline-outline { border-right: 0; border-bottom: 1px solid var(--line); }
      .timeline-outline-resize { display: none; }
      .timeline-workspace:not(.no-outline) .timeline-canvas { visibility: hidden; }
      .timeline-inspector { grid-column: auto; }
      .timeline-details { grid-template-columns: 1fr; }
   }
  `;
  return style;
}

function createToolbarButton(label: string, ariaLabel = label) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  button.setAttribute("aria-label", ariaLabel);
  button.title = ariaLabel;
  return button;
}

function createFilterField(label: string, control: HTMLInputElement | HTMLSelectElement) {
  const field = document.createElement("label");
  field.className = "timeline-filter-field";
  const caption = document.createElement("span");
  caption.textContent = label;
  field.append(caption, control);
  return field;
}

function createLayerChip(label: string, count: number, active: boolean, onToggle: () => void) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "timeline-layer-chip";
  button.setAttribute("aria-pressed", String(active));
  const text = document.createElement("span");
  text.textContent = label;
  const badge = document.createElement("span");
  badge.className = "timeline-layer-count";
  badge.textContent = String(count);
  button.append(text, badge);
  button.onclick = onToggle;
  return button;
}

function createLegend() {
  const legend = document.createElement("div");
  legend.className = "timeline-legend";
  legend.setAttribute("aria-label", t("Timeline legend"));
  for (const [className, label] of [
    ["timeline-legend-dot", t("Known date")],
    ["timeline-legend-range", t("Date span")],
    ["timeline-legend-approx", t("Year or month precision")],
  ]) {
    const item = document.createElement("span");
    item.className = "timeline-legend-item";
    const mark = document.createElement("span");
    mark.className = className;
    item.append(mark, document.createTextNode(label));
    legend.append(item);
  }
  return legend;
}

function renderSelection(
  details: HTMLElement,
  event: TimelineEvent,
  source: TimelineProjectionSource,
  definition: CalendarDefinition | null,
  displayCalendarName: string,
  typeLabels: ReadonlyMap<string, string>,
) {
  details.replaceChildren();
  const kicker = document.createElement("small");
  kicker.className = "timeline-inspector-kicker";
  kicker.textContent = layerLabel(event);
  const name = document.createElement("strong");
  name.textContent = event.entity.name;
  const type = document.createElement("small");
  type.className = "timeline-inspector-chip";
  type.textContent = resolveEntityTypeLabel(event.entity.type, typeLabels);
  const divider = document.createElement("hr");
  divider.className = "timeline-inspector-divider";
  const range = document.createElement("small");
  range.textContent = rangeLabel(event, definition);
  const calendar = document.createElement("small");
  calendar.textContent = t("Displayed on the {calendar} calendar", { calendar: displayCalendarName });
  details.append(kicker, name);
  if (type.textContent !== kicker.textContent) details.append(type);
  details.append(divider, range, calendar);
  const contextText = contextLabel(event);
  if (contextText) {
    const contextLine = document.createElement("small");
    contextLine.textContent = contextText;
    details.append(contextLine);
  }
  void appendMapAction(details, source, event.entity.id, "timeline-map-button");
}

function renderUndatedSelection(details: HTMLElement, event: UndatedEvent, source: TimelineProjectionSource) {
  details.replaceChildren();
  const kicker = document.createElement("small");
  kicker.className = "timeline-inspector-kicker";
  kicker.textContent = event.relativeYear === undefined ? t("Unplaced item") : t("Relative chronology");
  const name = document.createElement("strong");
  name.textContent = event.entity.name;
  const status = document.createElement("small");
  status.textContent =
    event.relativeYear === undefined
      ? t("No date yet — add a start or end date to place this event in the chronology.")
      : t("Relative chronology: {offset}. It is kept relative rather than converted to a Gregorian date.", {
          offset: relativeOffsetLabel(event.relativeYear),
        });
  details.append(kicker, name, status);
  const contextText = contextLabel(event);
  if (contextText) {
    const contextLine = document.createElement("small");
    contextLine.textContent = contextText;
    details.append(contextLine);
  }
  void appendMapAction(details, source, event.entity.id, "timeline-map-button");
}

function renderOutline(
  outline: HTMLElement,
  events: TimelineEvent[],
  definition: CalendarDefinition | null,
  selectedId: string | null,
  onSelect: (event: TimelineEvent) => void,
  typeLabels: ReadonlyMap<string, string>,
): void {
  const heading = document.createElement("span");
  heading.className = "timeline-outline-heading";
  heading.textContent = t("Chronological outline");
  outline.append(heading);
  let currentYear: number | null = null;
  for (const event of events) {
    const year = eventYear(event, definition);
    if (year !== currentYear) {
      currentYear = year;
      const yearHeading = document.createElement("div");
      yearHeading.className = "timeline-outline-year";
      yearHeading.textContent = String(year);
      outline.append(yearHeading);
    }
    const card = document.createElement("button");
    card.type = "button";
    card.className = `timeline-event-card${event.id === selectedId ? " is-selected" : ""}`;
    card.dataset.eventId = event.id;
    const name = document.createElement("strong");
    name.textContent = event.entity.name;
    const range = document.createElement("small");
    range.textContent = rangeLabel(event, definition);
    const meta = document.createElement("span");
    meta.className = "timeline-card-meta";
    const kind = document.createElement("span");
    kind.className = "timeline-card-kind";
    kind.textContent = layerLabel(event);
    const type = document.createElement("small");
    type.textContent = resolveEntityTypeLabel(event.entity.type, typeLabels);
    meta.append(kind);
    if (kind.textContent !== type.textContent) meta.append(type);
    card.append(name, range, meta);
    card.onclick = () => onSelect(event);
    outline.append(card);
  }
}

function toDataItem(event: TimelineEvent, definition: CalendarDefinition | null): DataItem {
  const partial = [event.startValue, event.endValue]
    .filter((value) => value !== undefined)
    .some((value) => ["year", "month"].includes(parseCalendarDate(value)?.precision ?? "day"));
  const itemLabel =
    event.pointRole && event.pointRole !== "point" && event.startLabel
      ? `${event.entity.name} · ${event.startLabel}`
      : event.entity.name;
  const item: DataItem = {
    id: event.id,
    content: itemLabel,
    group: groupForEvent(event),
    start: event.start,
    title: `${event.entity.name}\n${rangeLabel(event, definition)}`,
    className: [
      `timeline-${groupForEvent(event)}`,
      event.layer === "lifelines" ? "timeline-lifeline" : "",
      partial ? "timeline-imprecise" : "",
    ]
      .filter(Boolean)
      .join(" "),
  };
  if (event.end && event.end.getTime() !== event.start.getTime()) {
    item.end = event.end;
    item.type = "range";
  } else {
    item.type = "point";
  }
  return item;
}

function timelineGroups(events: readonly TimelineEvent[]): DataGroup[] {
  const counts = new Map<TimelineGroupId, number>();
  for (const event of events) {
    const group = groupForEvent(event);
    counts.set(group, (counts.get(group) ?? 0) + 1);
  }
  return [
    { id: "events", label: t("Events") },
    { id: "lifelines", label: t("Lifelines") },
    { id: "dates", label: t("Project dates") },
  ]
    .filter(({ id }) => counts.has(id as TimelineGroupId))
    .map(({ id, label }) => ({
      id,
      content: `${label} (${counts.get(id as TimelineGroupId) ?? 0})`,
      className: `timeline-group-${id}`,
    }));
}

function showError(shell: HTMLElement, cause: unknown) {
  const error = document.createElement("p");
  error.className = "timeline-error";
  error.textContent = cause instanceof Error ? cause.message : String(cause);
  shell.append(error);
}

export function mountTimeline(element: HTMLElement, source: TimelineProjectionSource) {
  let cancelled = false;
  let chart: Timeline | null = null;
  const canvas = document.createElement("div");
  canvas.className = "timeline-canvas";
  let detachRuler: (() => void) | undefined;
  let clustered = false;
  let generation = 0;
  let resizeObserver: ResizeObserver | null = null;
  let activeYear: number | null = null;
  let outlineWidth = 300;
  let outlineCollapsed = false;
  let compactOutline = false;
  let filtersOpen = false;
  let showTimelineEvents = true;
  let showProjectDates = false;
  let showLifelines = true;
  let searchQuery = "";
  let selectedEntityType = "";
  let selectedEventId: string | null = null;
  let selectedCalendarId = "gregorian";
  let selectedEraId = "";
  let sourceSnapshot: TimelineSourceSnapshot | null = null;
  let searchTimer: number | null = null;
  let removeOutlineResize: (() => void) | null = null;
  const style = createTimelineStyles();
  const render = async () => {
    const request = ++generation;
    try {
      resizeObserver?.disconnect();
      resizeObserver = null;
      removeOutlineResize?.();
      removeOutlineResize = null;
      detachRuler?.();
      detachRuler = undefined;
      let snapshot = sourceSnapshot;
      if (!snapshot) {
        const [entities, enabledManifests] = await Promise.all([source.listEntities(), source.listEnabledManifests()]);
        const calendarOptions = await loadCalendarOptions(source.listCalendarDefinition, entities);
        const entityTypes = new Set(
          source.module.schemas.flatMap((schema) => schema.entityTypes.map((entityType) => entityType.id)),
        );
        const contributionSpecs = discoverTimelineFieldSpecs(enabledManifests, source.module.id, get(manifestText));
        const contributionNamespaces = [...new Set(contributionSpecs.map((spec) => spec.namespace))];
        const loaded: LoadedTimelineEntry[] = await Promise.all(
          entities.map(async (entity) => {
            const isTimelineEntity = entityTypes.has(entity.type ?? "");
            const fields = isTimelineEntity ? await source.listOwnFields(entity.id) : {};
            const contributedRecords = (
              await Promise.all(
                contributionNamespaces.map(async (namespace) => {
                  try {
                    return await source.listSharedFields(entity.id, namespace);
                  } catch {
                    return [] as FieldRecord[];
                  }
                }),
              )
            ).flat();
            let sharedMapsFields: FieldRecord[] = [];
            try {
              // Shared chronology remains readable when Maps is disabled;
              // only the navigation service should disappear with it.
              if (isTimelineEntity) sharedMapsFields = await source.listSharedFields(entity.id, "maps");
            } catch {
              // A project without the optional Maps contract still renders
              // ordinary Timeline items instead of failing the projection.
            }
            const relativeYear = physicalOffset(
              sharedMapsFields.find((field) => field.key === "physicalChronology")?.value,
            );
            const relationships = isTimelineEntity ? await source.listRelationships(entity.id) : [];
            const contextRels = relationships.filter(
              (relationship) => relationship.type === "occurred_at" || relationship.type === "involves",
            );
            const targets = await Promise.all(
              contextRels.map((relationship) => source.getEntity(relationship.targetId)),
            );
            return {
              entity,
              fields,
              locationName: contextRels
                .map((relationship, index) => (relationship.type === "occurred_at" ? targets[index]?.name : undefined))
                .find((name): name is string => Boolean(name)),
              participantNames: contextRels
                .map((relationship, index) => (relationship.type === "involves" ? targets[index]?.name : undefined))
                .filter((name): name is string => Boolean(name)),
              eraIds: relationships
                .filter((relationship) => relationship.type === "during")
                .map((relationship) => relationship.targetId),
              calendarIds: relationships
                .filter((relationship) => relationship.type === "uses_calendar")
                .map((relationship) => relationship.targetId),
              relativeYear,
              contributions: buildFieldContributions(entity, contributedRecords, contributionSpecs),
            };
          }),
        );
        snapshot = {
          calendarOptions,
          loaded,
          typeLabels: buildTypeLabelMap([source.module, ...enabledManifests], (owner, type) =>
            get(manifestText)(owner, "type", type.id, type.name),
          ),
        };
        sourceSnapshot = snapshot;
      }
      const { calendarOptions, loaded, typeLabels } = snapshot;
      const typeLabel = (type: string | null | undefined) => resolveEntityTypeLabel(type, typeLabels);
      if (!calendarOptions.some((option) => option.id === selectedCalendarId)) selectedCalendarId = "gregorian";
      const selectedCalendarOption =
        calendarOptions.find((option) => option.id === selectedCalendarId) ?? calendarOptions[0];
      const selectedCalendar = selectedCalendarOption?.definition ?? null;
      const calendarDefinitions = new Map(
        calendarOptions
          .filter((option): option is CalendarOption & { definition: CalendarDefinition } => option.definition !== null)
          .map((option) => [option.id, option.definition]),
      );
      const entityTypes = new Set(
        source.module.schemas.flatMap((schema) => schema.entityTypes.map((entityType) => entityType.id)),
      );
      const dated: TimelineEvent[] = [];
      const contributed: TimelineEvent[] = [];
      const undated: UndatedEvent[] = [];
      const eras: TimelineEvent[] = [];
      for (const entry of loaded) {
        if (
          entry.entity.type !== "daena.timeline:calendar" &&
          (entityTypes.has(entry.entity.type ?? "") || entry.relativeYear !== null)
        ) {
          const { startsAt, endsAt } = entry.fields;
          const endValue = isSentinelDateValue(endsAt) ? undefined : endsAt;
          const startValue = isSentinelDateValue(startsAt) ? endValue : (startsAt ?? endValue);
          const startAnchor = timelineDateAnchor(startValue);
          if (!startAnchor) {
            if (entry.entity.type !== "daena.timeline:era")
              undated.push({ ...entry, relativeYear: entry.relativeYear ?? undefined });
          } else {
            const endAnchor = endValue ? timelineDateAnchor(endValue) : null;
            const item: TimelineEvent = {
              id: entry.entity.id,
              entity: entry.entity,
              startValue,
              endValue,
              layer: "timeline",
              locationName: entry.locationName,
              participantNames: entry.participantNames,
              eraIds: entry.eraIds,
              start: startAnchor.date,
              end: endAnchor && endAnchor.date.getTime() >= startAnchor.date.getTime() ? endAnchor.date : null,
            };
            if (entry.entity.type === "daena.timeline:era") eras.push(item);
            else dated.push(item);
          }
        }
        for (const contribution of entry.contributions) {
          const startAnchor = timelineDateAnchor(contribution.startValue);
          if (!startAnchor) continue;
          const endAnchor = contribution.endValue ? timelineDateAnchor(contribution.endValue) : null;
          contributed.push({
            id: `contribution:${contribution.id}`,
            entity: contribution.entity,
            startValue: contribution.startValue,
            endValue: contribution.endValue,
            startLabel: contribution.startLabel,
            endLabel: contribution.endLabel,
            pointRole: contribution.pointRole,
            layer: contribution.layer,
            participantNames: [],
            eraIds: entry.eraIds,
            start: startAnchor.date,
            end: endAnchor && endAnchor.date.getTime() >= startAnchor.date.getTime() ? endAnchor.date : null,
          });
        }
      }
      const eraOptions = loaded
        .filter((entry) => entry.entity.type === "daena.timeline:era")
        .map((entry) => ({
          id: entry.entity.id,
          name: entry.entity.name,
          start: entry.fields.startsAt,
          end: entry.fields.endsAt,
          calendarIds: entry.calendarIds,
        }));
      if (selectedEraId && !eraOptions.some((era) => era.id === selectedEraId)) selectedEraId = "";
      const scopedEra = eraOptions.find((era) => era.id === selectedEraId);
      const eraScopeDefinitions = Object.fromEntries(calendarDefinitions.entries()) as Record<
        string,
        CalendarDefinition
      >;
      const inScope = (event: { eraIds: readonly string[]; startValue?: unknown; endValue?: unknown }) =>
        !scopedEra ||
        belongsToEraScope({
          eraIds: event.eraIds,
          startValue: event.startValue,
          endValue: event.endValue,
          eraId: scopedEra.id,
          eraStart: scopedEra.start,
          eraEnd: scopedEra.end,
          calendarDefinition: resolveChronologyCalendarDefinition(
            event.startValue ?? event.endValue,
            scopedEra.calendarIds,
            eraScopeDefinitions,
          ),
        });
      const scopedDated = dated.filter(inScope);
      const scopedContributed = contributed.filter(inScope);
      const scopedUndated = scopedEra ? undated.filter((entry) => entry.eraIds.includes(scopedEra.id)) : undated;
      const scopedEras = scopedEra ? eras.filter((era) => era.entity.id === scopedEra.id) : eras;
      const allEvents = [...scopedDated, ...scopedContributed];
      const layerCounts = {
        events: scopedDated.length + scopedEras.length,
        lifelines: scopedContributed.filter((event) => event.layer === "lifelines").length,
        dates: scopedContributed.filter((event) => event.layer === "dates").length,
      };
      const availableEntityTypes = [
        ...new Set(
          [...allEvents, ...scopedEras, ...scopedUndated]
            .map((event) => event.entity.type)
            .filter((type): type is string => Boolean(type)),
        ),
      ].sort((left, right) => typeLabel(left).localeCompare(typeLabel(right)));
      if (selectedEntityType && !availableEntityTypes.includes(selectedEntityType)) selectedEntityType = "";
      const query = searchQuery.trim().toLocaleLowerCase();
      const plotted = [
        ...(showTimelineEvents ? scopedDated : []),
        ...scopedContributed.filter(
          (event) => (event.layer === "dates" && showProjectDates) || (event.layer === "lifelines" && showLifelines),
        ),
      ]
        .filter((event) => !selectedEntityType || event.entity.type === selectedEntityType)
        .filter((event) => matchesTimelineQuery(event, query))
        .sort((left, right) => left.start.getTime() - right.start.getTime() || left.id.localeCompare(right.id));
      const visibleEras = (showTimelineEvents ? scopedEras : [])
        .filter((era) => !selectedEntityType || era.entity.type === selectedEntityType)
        .filter((era) => matchesTimelineQuery(era, query));
      const years = [
        ...new Set([
          ...plotted.map((event) => eventYear(event, selectedCalendar)),
          ...visibleEras.map((era) => eventYear(era, selectedCalendar)),
        ]),
      ];
      if (activeYear !== null && !years.includes(activeYear)) activeYear = null;
      const visible =
        activeYear === null ? plotted : plotted.filter((event) => eventYear(event, selectedCalendar) === activeYear);
      const yearFilteredEras =
        activeYear === null
          ? visibleEras
          : visibleEras.filter((era) => eventYear(era, selectedCalendar) === activeYear);
      const visibleUndated = scopedUndated.filter(
        (entry) =>
          (!selectedEntityType || entry.entity.type === selectedEntityType) && matchesTimelineQuery(entry, query),
      );
      const selectedUndated = visibleUndated.find((entry) => entry.entity.id === selectedEventId);
      if (
        selectedEventId &&
        !selectedUndated &&
        !visible.some((event) => event.id === selectedEventId) &&
        !yearFilteredEras.some((era) => era.id === selectedEventId)
      )
        selectedEventId = null;
      if (cancelled || request !== generation) return;

      element.replaceChildren();
      element.className = "timeline-projection";
      const shell = document.createElement("div");
      shell.className = "timeline-shell";
      const calendarName =
        selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption
          ? t("Gregorian")
          : selectedCalendarOption.name;
      const noItems = !scopedEra && !dated.length && !eras.length && !undated.length && !contributed.length;
      source.reportSurfaceMeta?.({
        subtitle: noItems ? "" : `${chronologyCount(visible.length, visibleUndated.length)} · ${calendarName}`,
      });
      shell.append(style);
      let details: HTMLElement | null = null;
      const markSelection = (id: string | null) => {
        selectedEventId = id;
        for (const row of shell.querySelectorAll<HTMLButtonElement>("button[data-event-id]")) {
          const selected = row.dataset.eventId === id;
          row.classList.toggle("is-selected", selected);
          row.setAttribute("aria-pressed", String(selected));
        }
      };

      if (noItems) {
        const empty = document.createElement("p");
        empty.className = "timeline-empty";
        empty.textContent = t("Create an event or add a date to an entry to see it here.");
        shell.append(empty);
        element.append(shell);
        return;
      }

      if (allEvents.length === 0 && scopedEras.length === 0) {
        const empty = document.createElement("p");
        empty.className = "timeline-empty";
        empty.textContent =
          scopedContributed.length > 0
            ? t("No items are visible with the current date layers.")
            : t("No dated timeline items to plot yet.");
        const detailPanel = document.createElement("div");
        details = detailPanel;
        detailPanel.className = "timeline-details";
        const hint = document.createElement("small");
        hint.textContent = t("Choose an unplaced item below to inspect it.");
        detailPanel.append(hint);
        shell.append(empty, detailPanel);
      } else {
        const toolbar = document.createElement("div");
        toolbar.className = "timeline-toolbar";
        const controls = document.createElement("div");
        controls.className = "timeline-toolbar-controls";
        const search = document.createElement("input");
        search.type = "search";
        search.className = "timeline-search";
        search.value = searchQuery;
        search.placeholder = t("Name, type, place…");
        search.setAttribute("aria-label", t("Search timeline"));
        search.oninput = () => {
          searchQuery = search.value;
          const cursor = search.selectionStart ?? search.value.length;
          if (searchTimer !== null) window.clearTimeout(searchTimer);
          searchTimer = window.setTimeout(() => {
            searchTimer = null;
            void render().then(() => {
              const next = element.querySelector<HTMLInputElement>(".timeline-search");
              next?.focus();
              next?.setSelectionRange(cursor, cursor);
            });
          }, 160);
        };
        const scope = document.createElement("select");
        scope.className = "timeline-scope";
        scope.setAttribute("aria-label", t("Chronology scope"));
        const allDates = document.createElement("option");
        allDates.value = "";
        allDates.textContent = t("All dates");
        scope.append(allDates);
        for (const year of years) {
          const option = document.createElement("option");
          option.value = String(year);
          option.textContent = String(year);
          if (year === activeYear) option.selected = true;
          scope.append(option);
        }
        scope.onchange = () => {
          activeYear = scope.value ? Number(scope.value) : null;
          void render();
        };
        const calendar = document.createElement("select");
        calendar.className = "timeline-calendar";
        calendar.setAttribute("aria-label", t("Displayed calendar"));
        for (const optionValue of calendarOptions) {
          const option = document.createElement("option");
          option.value = optionValue.id;
          option.textContent = optionValue.id === "gregorian" ? t("Gregorian") : optionValue.name;
          option.selected = optionValue.id === selectedCalendarId;
          calendar.append(option);
        }
        calendar.onchange = () => {
          selectedCalendarId = calendar.value;
          activeYear = null;
          void render();
        };
        const typeFilter = document.createElement("select");
        typeFilter.className = "timeline-type-filter";
        const allTypes = document.createElement("option");
        allTypes.value = "";
        allTypes.textContent = t("All entity types");
        typeFilter.append(allTypes);
        for (const entityType of availableEntityTypes) {
          const option = document.createElement("option");
          option.value = entityType;
          option.textContent = typeLabel(entityType);
          option.selected = entityType === selectedEntityType;
          typeFilter.append(option);
        }
        typeFilter.onchange = () => {
          selectedEntityType = typeFilter.value;
          activeYear = null;
          void render();
        };
        const eraFilter = document.createElement("select");
        eraFilter.className = "timeline-era-filter";
        eraFilter.setAttribute("aria-label", "Era");
        const allEras = document.createElement("option");
        allEras.value = "";
        allEras.textContent = t("All history");
        eraFilter.append(allEras);
        for (const era of eraOptions) {
          const option = document.createElement("option");
          option.value = era.id;
          option.textContent = era.name;
          option.selected = era.id === selectedEraId;
          eraFilter.append(option);
        }
        eraFilter.onchange = () => {
          selectedEraId = eraFilter.value;
          const era = eraOptions.find((candidate) => candidate.id === selectedEraId);
          const calendarId = era?.calendarIds[0];
          if (calendarId && calendarOptions.some((option) => option.id === calendarId)) {
            selectedCalendarId = calendarId;
          }
          activeYear = null;
          void render();
        };
        controls.append(
          createFilterField(t("Era"), eraFilter),
          createFilterField(t("Calendar"), calendar),
          createFilterField(t("Entity type"), typeFilter),
          createFilterField(t("Year"), scope),
        );
        const actions = document.createElement("div");
        actions.className = "timeline-toolbar-actions";
        const zoomInButton = createToolbarButton("+", t("Zoom in"));
        const zoomOutButton = createToolbarButton("−", t("Zoom out"));
        const fitButton = createToolbarButton(t("Fit"), t("Fit timeline to visible items"));
        const outlineButton = createToolbarButton("");
        const filterCount = [
          !!selectedEraId,
          selectedCalendarId !== "gregorian",
          !!selectedEntityType,
          activeYear !== null,
          !showTimelineEvents,
          !showLifelines,
          showProjectDates,
        ].filter(Boolean).length;
        const filtersButton = createToolbarButton(t("Filters") + (filterCount ? ` (${filterCount})` : ""));
        filtersButton.className = "timeline-filters-button";
        actions.append(filtersButton, zoomOutButton, zoomInButton, fitButton, outlineButton);
        toolbar.append(createFilterField(t("Search"), search), actions);

        const layerbar = document.createElement("div");
        layerbar.className = "timeline-layerbar";
        const chips = document.createElement("div");
        chips.className = "timeline-layer-chips";
        chips.append(
          createLayerChip(t("Events"), layerCounts.events, showTimelineEvents, () => {
            showTimelineEvents = !showTimelineEvents;
            activeYear = null;
            void render();
          }),
          createLayerChip(t("Lifelines"), layerCounts.lifelines, showLifelines, () => {
            showLifelines = !showLifelines;
            activeYear = null;
            void render();
          }),
          createLayerChip(t("Project dates"), layerCounts.dates, showProjectDates, () => {
            showProjectDates = !showProjectDates;
            activeYear = null;
            void render();
          }),
        );
        layerbar.append(chips, createLegend());

        const workspace = document.createElement("div");
        workspace.className = "timeline-workspace";
        workspace.style.setProperty("--timeline-outline-width", `${outlineWidth}px`);
        const showFilters = () => {
          controls.hidden = layerbar.hidden = !filtersOpen;
          filtersButton.setAttribute("aria-expanded", String(filtersOpen));
        };
        filtersButton.onclick = () => {
          filtersOpen = !filtersOpen;
          showFilters();
        };
        showFilters();
        const compact = () => shell.clientWidth <= 760;
        const layout = () => {
          const narrow = compact();
          const shown = narrow ? compactOutline : !outlineCollapsed;
          workspace.classList.toggle("no-outline", !shown);
          const label = shown ? (narrow ? t("Show chart") : t("Hide outline")) : t("Show outline");
          if (outlineButton.title !== label) outlineButton.textContent = outlineButton.title = label;
          outlineButton.setAttribute("aria-label", label);
          zoomInButton.hidden = zoomOutButton.hidden = narrow && shown;
        };
        outlineButton.onclick = () => {
          if (compact()) compactOutline = !compactOutline;
          else outlineCollapsed = !outlineCollapsed;
          layout();
          chart?.redraw();
          outline.querySelector(".is-selected")?.scrollIntoView({ block: "nearest" });
        };
        const outline = document.createElement("aside");
        outline.className = "timeline-outline";
        const detailPanel = document.createElement("div");
        details = detailPanel;
        detailPanel.className = "timeline-details timeline-inspector";
        const hint = document.createElement("small");
        hint.textContent = t("Select an item to inspect its dates, type, and related context.");
        detailPanel.append(hint);
        const selectEvent = (event: TimelineEvent) => {
          markSelection(event.id);
          if (event.entity.type === "daena.timeline:era") {
            if (selectedEraId !== event.entity.id) {
              selectedEraId = event.entity.id;
              const era = eraOptions.find((candidate) => candidate.id === event.entity.id);
              const calendarId = era?.calendarIds[0];
              if (calendarId && calendarOptions.some((option) => option.id === calendarId)) {
                selectedCalendarId = calendarId;
              }
              void render();
              return;
            }
            chart?.setSelection([]);
            chart?.moveTo(event.start, {
              animation: matchMedia("(prefers-reduced-motion: reduce)").matches
                ? false
                : { duration: 220, easingFunction: "easeInOutQuad" },
            });
          } else {
            chart?.setSelection([event.id]);
            // Selecting a visible caption should not pan its neighbours out of view.
            const caption = canvas.querySelector(".vis-selected .vis-item-content")?.getBoundingClientRect();
            const plot = canvas.querySelector(".vis-panel.vis-center")?.getBoundingClientRect();
            if (!caption || !plot || caption.left < plot.left || caption.right > plot.right)
              chart?.focus(event.id, {
                zoom: false,
                animation: matchMedia("(prefers-reduced-motion: reduce)").matches
                  ? false
                  : { duration: 220, easingFunction: "easeInOutQuad" },
              });
          }
          renderSelection(
            detailPanel,
            event,
            source,
            selectedCalendar,
            selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption
              ? t("Gregorian")
              : selectedCalendarOption.name,
            typeLabels,
          );
        };
        if (visible.length > 0 || yearFilteredEras.length > 0) {
          if (yearFilteredEras.length > 0) {
            const heading = document.createElement("span");
            heading.className = "timeline-outline-heading";
            heading.textContent = t("Eras");
            outline.append(heading);
            for (const era of yearFilteredEras) {
              const card = document.createElement("button");
              card.type = "button";
              card.className = "timeline-event-card";
              card.dataset.eventId = era.id;
              card.classList.toggle("is-selected", era.id === selectedEventId);
              card.textContent = era.entity.name;
              card.onclick = () => selectEvent(era);
              outline.append(card);
            }
          }
          if (visible.length > 0)
            renderOutline(outline, visible, selectedCalendar, selectedEventId, selectEvent, typeLabels);
        } else {
          const empty = document.createElement("p");
          empty.className = "timeline-empty";
          empty.textContent = t("No items match the current filters.");
          outline.append(empty);
        }
        {
          const resizeHandle = document.createElement("div");
          resizeHandle.className = "timeline-outline-resize";
          resizeHandle.setAttribute("role", "separator");
          resizeHandle.setAttribute("aria-label", t("Resize chronological outline"));
          resizeHandle.tabIndex = 0;
          resizeHandle.onpointerdown = (event) => {
            event.preventDefault();
            const startX = event.clientX;
            const startWidth = outlineWidth;
            const onMove = (move: PointerEvent) => {
              outlineWidth = Math.max(210, Math.min(520, startWidth + move.clientX - startX));
              workspace.style.setProperty("--timeline-outline-width", `${outlineWidth}px`);
              chart?.redraw();
            };
            const onUp = () => {
              window.removeEventListener("pointermove", onMove);
              window.removeEventListener("pointerup", onUp);
              removeOutlineResize = null;
            };
            removeOutlineResize = onUp;
            window.addEventListener("pointermove", onMove);
            window.addEventListener("pointerup", onUp, { once: true });
          };
          workspace.append(outline, resizeHandle, canvas, detailPanel);
        }
        const selectedEvent = selectedEventId
          ? (visible.find((event) => event.id === selectedEventId) ??
            yearFilteredEras.find((era) => era.id === selectedEventId))
          : undefined;
        if (selectedEvent)
          renderSelection(
            detailPanel,
            selectedEvent,
            source,
            selectedCalendar,
            selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption
              ? t("Gregorian")
              : selectedCalendarOption.name,
            typeLabels,
          );
        shell.append(toolbar, controls, layerbar, workspace);
        element.append(shell);
        layout();

        const { Timeline: TimelineCtor, moment } = await import("vis-timeline/standalone");
        if (cancelled || request !== generation) return;

        const eventsById = new Map([...visible, ...yearFilteredEras].map((event) => [event.id, event] as const));
        const options: TimelineOptions = {
          moment: moment.utc,
          stack: true,
          stackSubgroups: true,
          selectable: true,
          multiselect: false,
          zoomable: true,
          moveable: true,
          showCurrentTime: false,
          orientation: "top",
          margin: { item: { horizontal: 8, vertical: 6 }, axis: 12 },
          tooltip: { followMouse: true },
          format: {
            minorLabels: (value, scale) => formatMinorTick(value, selectedCalendar, scale),
            majorLabels: (value, scale) => formatAxisDate(value, selectedCalendar, scale === "month" ? "year" : scale),
          },
        };
        if (visible.length >= 40) {
          options.cluster = { titleTemplate: t("{count} events"), showStipes: true, maxItems: 8 };
        }
        const groups = timelineGroups(visible);
        const items: DataItem[] = [
          ...yearFilteredEras.map((era) => {
            const item: DataItem = {
              id: era.id,
              content: era.entity.name,
              start: era.start,
              end: eraEnd(era),
              type: "background",
              title: era.entity.name,
            };
            return item;
          }),
          ...visible.map((event) => toDataItem(event, selectedCalendar)),
        ];
        // vis initializes its cluster generator at construction. Crossing
        // the threshold changes that mode but must not reset the viewport.
        const previous = chart?.getWindow();
        if (chart && clustered !== !!options.cluster) {
          chart.destroy();
          chart = null;
        }
        // vis runs an automatic Fit on its first changed event. Supply the
        // desired range at construction too, including after a cluster switch.
        const fittedWindow = () => {
          const single = yearFilteredEras.length ? null : singlePointWindow(visible);
          if (single) return single;
          let min = Infinity;
          let max = -Infinity;
          for (const item of items) {
            min = Math.min(min, +item.start);
            max = Math.max(max, +(item.end ?? item.start));
          }
          if (!(max > min)) return null;
          // Leave a caption lane after the last date, excluding the group gutter.
          const width = canvas.clientWidth - (canvas.querySelector(".vis-panel.vis-left")?.clientWidth || 100);
          const margin = Math.min(1.25, 192 / Math.max(1, width - 188));
          return { start: new Date(min - (max - min) * 0.04), end: new Date(max + (max - min) * margin) };
        };
        if (!chart) {
          Object.assign(options, previous ?? fittedWindow());
          const cluster = options.cluster;
          if (cluster) {
            // Wait for a measured plot. Clustering against a zero-width
            // initial range can hide the cluster until the first zoom.
            delete options.cluster;
            options.onInitialDrawComplete = () => {
              if (!cancelled && request === generation) chart?.setOptions({ cluster });
            };
          }
          chart = new TimelineCtor(canvas, items, groups, options);
          clustered = !!cluster;
        } else {
          chart.off("select");
          chart.off("click");
          chart.setOptions(options);
          chart.setGroups(groups);
          chart.setItems(items);
        }
        detachRuler = attachRuler(canvas, chart, selectedCalendar);
        if (previous) chart.setWindow(previous.start, previous.end, { animation: false });
        const fit = () => {
          const animation = matchMedia("(prefers-reduced-motion: reduce)").matches
            ? false
            : { duration: 320, easingFunction: "easeInOutQuad" as const };
          const range = fittedWindow();
          if (range) chart?.setWindow(range.start, range.end, { animation });
          else chart?.fit({ animation });
        };
        chart.setSelection(selectedEvent ? [selectedEvent.id] : []);

        zoomInButton.onclick = () => chart?.zoomIn(0.4);
        zoomOutButton.onclick = () => chart?.zoomOut(0.4);
        fitButton.onclick = fit;

        chart.on("select", (properties) => {
          const selectedId = properties.items[0];
          const event = selectedId != null ? eventsById.get(String(selectedId)) : undefined;
          if (!event) {
            markSelection(null);
            detailPanel.replaceChildren(hint);
            return;
          }
          selectEvent(event);
        });
        chart.on("click", (properties) => {
          const clickedId = properties.item != null ? String(properties.item) : "";
          const clicked = clickedId ? eventsById.get(clickedId) : undefined;
          if (clicked) {
            selectEvent(clicked);
            return;
          }
          const time = properties.time instanceof Date ? properties.time : null;
          const era = time ? eraAtTime(yearFilteredEras, time) : undefined;
          if (era) {
            selectEvent(era);
            return;
          }
          if (properties.item != null) return;
          markSelection(null);
          chart?.setSelection([]);
          detailPanel.replaceChildren(hint);
        });

        resizeObserver = new ResizeObserver(() => {
          layout();
          chart?.redraw();
        });
        resizeObserver.observe(shell);
        resizeObserver.observe(canvas);
      }

      if (visibleUndated.length > 0) {
        const note = document.createElement("div");
        note.className = "timeline-undated";
        const label = document.createElement("small");
        label.textContent = scopedEra
          ? t("Unplaced in this era")
          : visibleUndated.some((entry) => entry.relativeYear !== undefined)
            ? t("Unplaced or relative items")
            : t("Unplaced items");
        const list = document.createElement("div");
        list.className = "timeline-undated-list";
        for (const entry of visibleUndated) {
          const button = document.createElement("button");
          button.type = "button";
          button.textContent =
            entry.relativeYear === undefined
              ? entry.entity.name
              : `${entry.entity.name} · ${relativeOffsetLabel(entry.relativeYear)}`;
          button.dataset.eventId = entry.entity.id;
          button.onclick = () => {
            markSelection(entry.entity.id);
            chart?.setSelection([]);
            if (details) renderUndatedSelection(details, entry, source);
          };
          list.append(button);
        }
        note.append(label, list);
        shell.append(note);
      }
      markSelection(selectedEventId);
      if (details && selectedUndated) renderUndatedSelection(details, selectedUndated, source);
      if (!element.contains(shell)) element.append(shell);
    } catch (cause) {
      if (cancelled || request !== generation) return;
      console.error("timeline projection failed", cause);
      element.replaceChildren();
      element.className = "timeline-projection";
      const shell = document.createElement("div");
      shell.className = "timeline-shell";
      shell.append(style);
      showError(shell, cause);
      element.append(shell);
    }
  };
  const refreshLanguage = () => {
    sourceSnapshot = null;
    void render();
  };
  window.addEventListener("daena:language", refreshLanguage);
  void render();
  return () => {
    window.removeEventListener("daena:language", refreshLanguage);
    cancelled = true;
    detachRuler?.();
    if (searchTimer !== null) window.clearTimeout(searchTimer);
    searchTimer = null;
    resizeObserver?.disconnect();
    resizeObserver = null;
    removeOutlineResize?.();
    removeOutlineResize = null;
    chart?.destroy();
    chart = null;
    element.replaceChildren();
  };
}
