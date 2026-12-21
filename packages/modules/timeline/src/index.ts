import { get } from "svelte/store";
import { manifestText } from "../../projection-labels.ts";
import { translatePluginText as t } from "../../plugin-i18n.ts";
import type { Timeline, DataGroup, DataItem, TimelineOptions } from "vis-timeline";
import { buildTypeLabelMap, resolveEntityTypeLabel, type FieldRecord } from "../../../module-api/src/index";
import { type TimelineProjectionSource } from "./projection-source";
import { parseCalendarDate } from "./calendar-date";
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
  colorsForLayer,
  contextLabel,
  eraAtTime,
  eraEnd,
  eventYear,
  formatAxisDate,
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
    .timeline-shell { display: grid; gap: 0; background: var(--surface); }
    .timeline-toolbar { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; padding: 10px 14px; border-bottom: 1px solid var(--line-soft); background: var(--surface); }
    .timeline-toolbar-controls { display: flex; align-items: flex-end; flex: 1; flex-wrap: wrap; gap: 8px; }
    .timeline-toolbar-actions { display: flex; align-items: center; gap: 5px; }
    .timeline-toolbar button { border: 1px solid var(--line-strong); border-radius: 7px; padding: 7px 9px; background: var(--surface); color: var(--ink-muted); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-toolbar button:hover, .timeline-toolbar button:focus-visible { border-color: var(--accent); color: var(--theme-warning-text, #55351f); outline: none; }
    .timeline-filter-field { display: grid; gap: 3px; color: var(--ink-muted); font: 600 8px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .045em; text-transform: uppercase; }
    .timeline-filter-field input, .timeline-filter-field select { height: 30px; border: 1px solid var(--line-strong); border-radius: 7px; padding: 0 9px; background: var(--surface); color: var(--theme-neutral-text-soft, #51483e); font: 500 10px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: 0; text-transform: none; }
    .timeline-filter-field input:focus-visible, .timeline-filter-field select:focus-visible { border-color: var(--accent); box-shadow: 0 0 0 2px rgba(180, 119, 63, .12); outline: none; }
    .timeline-search { width: min(230px, 28vw); }
    .timeline-scope, .timeline-calendar, .timeline-type-filter { min-width: 120px; }
    .timeline-layerbar { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--line-soft); background: var(--theme-warning-bg, #fbf8f0); }
    .timeline-layer-chips, .timeline-legend { display: flex; align-items: center; flex-wrap: wrap; gap: 6px; }
    .timeline-layer-chip { display: inline-flex; align-items: center; gap: 6px; border: 1px solid var(--line-strong); border-radius: 999px; padding: 5px 9px; background: var(--surface); color: var(--theme-neutral-text-soft, #766c60); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-layer-chip[aria-pressed="true"] { border-color: var(--theme-warning-border, #9c6c3d); background: var(--theme-warning-bg, #f1e4d3); color: var(--theme-warning-text, #51351f); }
    .timeline-layer-count { min-width: 17px; border-radius: 999px; padding: 1px 5px; background: rgba(48, 44, 38, .08); text-align: center; font-size: 9px; }
    .timeline-legend { color: var(--ink-muted); font: 9px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-legend-item { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; }
    .timeline-legend-dot { width: 7px; height: 7px; border: 2px solid var(--theme-warning-border, #a56d32); border-radius: 50%; background: var(--surface); }
    .timeline-legend-range { width: 18px; height: 6px; border: 1px solid var(--theme-success-border, #4f705a); border-radius: 999px; background: var(--theme-success-bg, #dfeae2); }
    .timeline-legend-approx { width: 18px; height: 6px; border: 1px dashed var(--ink-muted); border-radius: 2px; }
    .timeline-workspace { display: grid; grid-template-columns: var(--timeline-outline-width, 300px) 8px minmax(360px, 1fr) minmax(220px, 270px); min-height: 420px; }
    .timeline-outline { overflow: auto; max-height: min(62vh, 620px); padding: 10px; border-right: 1px solid var(--line-soft); background: var(--surface); }
    .timeline-outline-resize { cursor: col-resize; background: var(--surface-warm); touch-action: none; }
    .timeline-outline-resize: hover, .timeline-outline-resize:focus-visible { background: var(--theme-warning-border, #dfcfb8); outline: none; }
    .timeline-outline-heading { display: block; margin: 4px 5px 8px; color: var(--ink-muted); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .04em; text-transform: uppercase; }
    .timeline-outline-year { margin: 12px 5px 5px; color: var(--ink-muted); font: 600 12px var(--font-display, Georgia, serif); }
    .timeline-event-card { display: grid; width: 100%; gap: 4px; margin: 2px 0; padding: 8px 9px; border: 1px solid transparent; border-radius: 8px; background: transparent; color: inherit; text-align: left; cursor: pointer; }
    .timeline-event-card:hover, .timeline-event-card:focus-visible, .timeline-event-card.is-selected { border-color: var(--line-strong); background: var(--theme-warning-bg, #f7f1e7); outline: none; }
    .timeline-event-card strong { color: var(--theme-neutral-text, #302c26); font: 600 11px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-event-card small { color: var(--ink-muted); font: 10px/1.35 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-card-meta { display: flex; align-items: center; justify-content: space-between; gap: 6px; }
    .timeline-card-kind { border-radius: 999px; padding: 2px 5px; background: var(--theme-warning-bg, #eee6da); color: var(--theme-neutral-text-soft, #786b5d); font: 600 8px Inter, ui-sans-serif, system-ui, sans-serif; letter-spacing: .025em; text-transform: uppercase; }
    .timeline-canvas { position: relative; height: min(62vh, 620px); min-height: 420px; background: radial-gradient(circle at 50% 42%, var(--theme-warning-bg, #fffdf7) 0, var(--theme-warning-bg, #fbf8f0) 52%, var(--surface-warm) 100%); }
    .timeline-canvas .vis-timeline { border: 0; background: transparent; }
    .timeline-canvas .vis-panel.vis-background, .timeline-canvas .vis-panel.vis-center, .timeline-canvas .vis-panel.vis-left, .timeline-canvas .vis-panel.vis-right, .timeline-canvas .vis-panel.vis-top, .timeline-canvas .vis-panel.vis-bottom { border-color: var(--line-soft); }
    .timeline-canvas .vis-time-axis .vis-text { color: var(--ink-muted); font: 10px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-canvas .vis-time-axis .vis-grid.vis-minor { border-color: var(--theme-warning-border, #efe7db); }
    .timeline-canvas .vis-time-axis .vis-grid.vis-major { border-color: var(--theme-warning-border, #e0d5c4); }
    .timeline-canvas .vis-item { border-width: 1px; border-radius: 7px; font: 600 11px Inter, ui-sans-serif, system-ui, sans-serif; box-shadow: 0 0 0 1px rgba(48, 44, 38, 0.06); }
    .timeline-canvas .vis-item.vis-selected { box-shadow: 0 0 0 2px rgba(139, 92, 46, 0.28); }
    .timeline-canvas .vis-item.vis-background { background: rgba(180, 119, 63, 0.12); color: var(--ink-muted); border: 0; box-shadow: none; font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-canvas .vis-item.timeline-lifeline { border-radius: 999px; }
    .timeline-canvas .vis-item.timeline-imprecise { border-style: dashed; }
    .timeline-canvas .vis-item.vis-point .vis-dot { border-width: 2px; }
    .timeline-canvas .vis-item .vis-item-content { padding: 3px 8px; }
    .timeline-canvas .vis-labelset .vis-label, .timeline-canvas .vis-foreground .vis-group { border-color: var(--line-soft); }
    .timeline-canvas .vis-labelset .vis-label { background: color-mix(in srgb, var(--surface) 88%, transparent); color: var(--ink-soft); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-canvas .vis-labelset .vis-label .vis-inner { padding: 8px 10px; }
    .timeline-canvas .vis-item.timeline-lifeline .vis-item-content { display: inline-flex; align-items: center; gap: 6px; }
    .timeline-canvas .vis-item.timeline-lifeline .vis-item-content::before, .timeline-canvas .vis-item.timeline-lifeline .vis-item-content::after { content: ""; width: 6px; height: 6px; flex: 0 0 auto; border: 1px solid currentColor; border-radius: 50%; background: var(--surface); }
    .timeline-details { display: grid; align-content: start; gap: 9px; min-height: 55px; padding: 16px; background: var(--surface); color: var(--ink-muted); font: 11px/1.45 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-inspector { overflow: auto; max-height: min(62vh, 620px); border-left: 1px solid var(--line-soft); }
    .timeline-details strong { color: var(--theme-neutral-text, #302c26); font: 500 18px/1.15 var(--font-display, Georgia, serif); }
    .timeline-details small { color: var(--ink-muted); }
    .timeline-inspector-kicker { color: var(--theme-warning-text, #9a6a3b) !important; font: 700 8px Inter, ui-sans-serif, system-ui, sans-serif !important; letter-spacing: .08em; text-transform: uppercase; }
    .timeline-inspector-chip { width: fit-content; border-radius: 999px; padding: 3px 7px; background: var(--theme-warning-bg, #f1ebe1); color: var(--theme-neutral-text-soft, #6f6559) !important; font-size: 9px !important; }
    .timeline-inspector-divider { width: 32px; height: 1px; margin: 2px 0; border: 0; background: var(--line-strong); }
    .timeline-map-button { width: fit-content; padding: 5px 9px; border: 1px solid var(--line-strong); border-radius: 7px; background: var(--surface); color: var(--ink-muted); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-map-button:hover, .timeline-map-button:focus-visible { border-color: var(--accent); color: var(--theme-warning-text, #55351f); outline: none; }
    .timeline-empty, .timeline-undated, .timeline-error { margin: 0; padding: 28px 18px; color: var(--ink-muted); font: 12px/1.5 Inter, ui-sans-serif, system-ui, sans-serif; }
    .timeline-undated { padding: 12px 15px; border-top: 1px solid var(--line-soft); background: var(--surface); }
    .timeline-undated-list { display: flex; flex-wrap: wrap; gap: 7px; margin-top: 8px; }
    .timeline-undated-list button { border: 1px solid var(--line-strong); border-radius: 999px; padding: 5px 8px; background: var(--surface); color: var(--ink-muted); font: 600 10px Inter, ui-sans-serif, system-ui, sans-serif; cursor: pointer; }
    .timeline-undated-list button:hover, .timeline-undated-list button:focus-visible { border-color: var(--accent); color: var(--theme-warning-text, #55351f); outline: none; }
    .timeline-error { color: var(--theme-danger-text, #9a4d3f); }
    @media (max-width: 1100px) {
      .timeline-workspace { grid-template-columns: var(--timeline-outline-width, 270px) 8px minmax(340px, 1fr); }
      .timeline-inspector { grid-column: 1 / -1; max-height: none; border-top: 1px solid var(--line-soft); border-left: 0; }
      .timeline-details { grid-template-columns: minmax(160px, .7fr) minmax(220px, 1.3fr); }
    }
    @media (max-width: 760px) {
      .timeline-toolbar { align-items: stretch; flex-direction: column; }
      .timeline-search { width: min(100%, 320px); }
      .timeline-layerbar { align-items: flex-start; flex-direction: column; }
      .timeline-workspace { grid-template-columns: 1fr !important; }
      .timeline-outline { max-height: 260px; border-right: 0; border-bottom: 1px solid var(--line-soft); }
      .timeline-outline-resize { display: none; }
      .timeline-canvas { height: 420px; min-height: 320px; }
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

async function showOnMap(source: TimelineProjectionSource, entityId: string) {
  try {
    const result = await source.focusEntity(entityId);
    if (result.status === "multiple-links" && result.locations.length > 0) {
      const location = result.locations[0];
      await source.openMap({ mapEntityId: location.mapEntityId, linkId: location.id });
    }
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : String(cause);
    if (
      message.includes("not-on-map") ||
      message.includes("link-unresolved") ||
      message.includes("map-unavailable") ||
      message.includes("forbidden") ||
      message.includes("denied")
    )
      return;
    console.error("show on map failed", cause);
  }
}

async function appendShowOnMapButton(
  details: HTMLElement,
  source: TimelineProjectionSource,
  entityId: string,
  selectionKey: string,
) {
  if (!source.mapsNavigationEnabled()) return;
  try {
    const locations = await source.listLocations(entityId);
    if (locations.length === 0 || details.dataset.selectionKey !== selectionKey) return;
    const mapButton = document.createElement("button");
    mapButton.type = "button";
    mapButton.className = "timeline-map-button";
    mapButton.textContent = t("Show on map");
    mapButton.onclick = () => void showOnMap(source, entityId);
    details.append(mapButton);
  } catch {
    // A project without map locations still shows the inspector without the action.
  }
}

function renderSelection(
  details: HTMLElement,
  event: TimelineEvent,
  source: TimelineProjectionSource,
  definition: CalendarDefinition | null,
  displayCalendarName: string,
  typeLabels: ReadonlyMap<string, string>,
) {
  const selectionKey = event.id;
  details.dataset.selectionKey = selectionKey;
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
  details.append(kicker, name, type, divider, range, calendar);
  const contextText = contextLabel(event);
  if (contextText) {
    const contextLine = document.createElement("small");
    contextLine.textContent = contextText;
    details.append(contextLine);
  }
  void appendShowOnMapButton(details, source, event.entity.id, selectionKey);
}

function renderUndatedSelection(details: HTMLElement, event: UndatedEvent, source: TimelineProjectionSource) {
  const selectionKey = event.entity.id;
  details.dataset.selectionKey = selectionKey;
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
      : t("Relative chronology: {offset}. It is kept relative rather than converted to a Gregorian date.", { offset: relativeOffsetLabel(event.relativeYear) });
  details.append(kicker, name, status);
  const contextText = contextLabel(event);
  if (contextText) {
    const contextLine = document.createElement("small");
    contextLine.textContent = contextText;
    details.append(contextLine);
  }
  void appendShowOnMapButton(details, source, event.entity.id, selectionKey);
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
    meta.append(kind, type);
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
    style: `background-color:${event.colors.fill};border-color:${event.colors.border};color:${event.colors.text};`,
  };
  if (event.end && event.end.getTime() !== event.start.getTime()) {
    item.end = event.end;
    item.type = "range";
  } else if (event.pointRole) {
    item.type = "point";
  } else {
    item.type = "box";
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
        let resizeObserver: ResizeObserver | null = null;
        let activeYear: number | null = null;
        let outlineWidth = 300;
        let outlineCollapsed = false;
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
          try {
            resizeObserver?.disconnect();
            resizeObserver = null;
            removeOutlineResize?.();
            removeOutlineResize = null;
            chart?.destroy();
            chart = null;
            let snapshot = sourceSnapshot;
            if (!snapshot) {
              const [entities, enabledManifests] = await Promise.all([
                source.listEntities(),
                source.listEnabledManifests(),
              ]);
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
                      .map((relationship, index) =>
                        relationship.type === "occurred_at" ? targets[index]?.name : undefined,
                      )
                      .find((name): name is string => Boolean(name)),
                    participantNames: contextRels
                      .map((relationship, index) =>
                        relationship.type === "involves" ? targets[index]?.name : undefined,
                      )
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
                typeLabels: buildTypeLabelMap([source.module, ...enabledManifests], (owner, type) => get(manifestText)(owner, "type", type.id, type.name)),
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
                .filter(
                  (option): option is CalendarOption & { definition: CalendarDefinition } => option.definition !== null,
                )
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
                const startValue = entry.fields.startsAt ?? entry.fields.endsAt;
                const startAnchor = timelineDateAnchor(startValue);
                if (!startAnchor) {
                  if (entry.entity.type !== "daena.timeline:era")
                    undated.push({ ...entry, relativeYear: entry.relativeYear ?? undefined });
                } else {
                  const endValue = entry.fields.endsAt;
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
                    colors: colorsForLayer("timeline", entry.entity.id),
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
                  colors: colorsForLayer(contribution.layer, contribution.entity.id),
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
                [...allEvents, ...scopedEras]
                  .map((event) => event.entity.type)
                  .filter((type): type is string => Boolean(type)),
              ),
            ].sort((left, right) => typeLabel(left).localeCompare(typeLabel(right)));
            if (selectedEntityType && !availableEntityTypes.includes(selectedEntityType)) selectedEntityType = "";
            const query = searchQuery.trim().toLocaleLowerCase();
            const plotted = [
              ...(showTimelineEvents ? scopedDated : []),
              ...scopedContributed.filter(
                (event) =>
                  (event.layer === "dates" && showProjectDates) || (event.layer === "lifelines" && showLifelines),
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
              activeYear === null
                ? plotted
                : plotted.filter((event) => eventYear(event, selectedCalendar) === activeYear);
            const yearFilteredEras =
              activeYear === null
                ? visibleEras
                : visibleEras.filter((era) => eventYear(era, selectedCalendar) === activeYear);
            if (
              selectedEventId &&
              !visible.some((event) => event.id === selectedEventId) &&
              !yearFilteredEras.some((era) => era.id === selectedEventId)
            )
              selectedEventId = null;
            if (cancelled) return;

            element.replaceChildren();
            element.className = "timeline-projection";
            const shell = document.createElement("div");
            shell.className = "timeline-shell";
            const calendarName = selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption ? t("Gregorian") : selectedCalendarOption.name;
            source.reportSurfaceMeta?.({
              subtitle: `${chronologyCount(visible.length, scopedUndated.length)} · ${calendarName}`,
            });
            shell.append(style);
            let details: HTMLElement | null = null;

            if (allEvents.length === 0 && scopedEras.length === 0 && scopedUndated.length === 0) {
              const empty = document.createElement("p");
              empty.className = "timeline-empty";
              empty.textContent = t("No timeline items yet.");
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
                selectedEventId = null;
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
                selectedEventId = null;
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
                selectedEventId = null;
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
                selectedEventId = null;
                void render();
              };
              controls.append(
                createFilterField(t("Search"), search),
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
              const outlineButton = createToolbarButton(outlineCollapsed ? t("Show outline") : t("Hide outline"));
              outlineButton.onclick = () => {
                outlineCollapsed = !outlineCollapsed;
                void render();
              };
              actions.append(zoomOutButton, zoomInButton, fitButton, outlineButton);
              toolbar.append(controls, actions);

              const layerbar = document.createElement("div");
              layerbar.className = "timeline-layerbar";
              const chips = document.createElement("div");
              chips.className = "timeline-layer-chips";
              chips.append(
                createLayerChip(t("Events"), layerCounts.events, showTimelineEvents, () => {
                  showTimelineEvents = !showTimelineEvents;
                  activeYear = null;
                  selectedEventId = null;
                  void render();
                }),
                createLayerChip(t("Lifelines"), layerCounts.lifelines, showLifelines, () => {
                  showLifelines = !showLifelines;
                  activeYear = null;
                  selectedEventId = null;
                  void render();
                }),
                createLayerChip(t("Project dates"), layerCounts.dates, showProjectDates, () => {
                  showProjectDates = !showProjectDates;
                  activeYear = null;
                  selectedEventId = null;
                  void render();
                }),
              );
              layerbar.append(chips, createLegend());

              const workspace = document.createElement("div");
              workspace.className = "timeline-workspace";
              if (outlineCollapsed) workspace.style.gridTemplateColumns = "minmax(360px, 1fr) minmax(220px, 270px)";
              else workspace.style.setProperty("--timeline-outline-width", `${outlineWidth}px`);
              const outline = document.createElement("aside");
              outline.className = "timeline-outline";
              const canvas = document.createElement("div");
              canvas.className = "timeline-canvas";
              const detailPanel = document.createElement("div");
              details = detailPanel;
              detailPanel.className = "timeline-details timeline-inspector";
              const hint = document.createElement("small");
              hint.textContent = t("Select an item to inspect its dates, type, and related context.");
              detailPanel.append(hint);
              const selectEvent = (event: TimelineEvent) => {
                selectedEventId = event.id;
                for (const card of outline.querySelectorAll<HTMLButtonElement>(".timeline-event-card"))
                  card.classList.toggle("is-selected", card.dataset.eventId === event.id);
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
                  chart?.moveTo(event.start, { animation: { duration: 220, easingFunction: "easeInOutQuad" } });
                } else {
                  chart?.setSelection([event.id]);
                  chart?.focus(event.id, {
                    zoom: false,
                    animation: { duration: 220, easingFunction: "easeInOutQuad" },
                  });
                }
                renderSelection(
                  detailPanel,
                  event,
                  source,
                  selectedCalendar,
                  selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption ? t("Gregorian") : selectedCalendarOption.name,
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
                  renderOutline(
                    outline,
                    visible,
                    selectedCalendar,
                    selectedEventId,
                    selectEvent,
                    typeLabels,
                  );
              } else {
                const empty = document.createElement("p");
                empty.className = "timeline-empty";
                empty.textContent = t("No items match the current filters.");
                outline.append(empty);
              }
              if (!outlineCollapsed) {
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
              } else {
                workspace.append(canvas, detailPanel);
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
                  selectedCalendarOption?.id === "gregorian" || !selectedCalendarOption ? t("Gregorian") : selectedCalendarOption.name,
                  typeLabels,
                );
              shell.append(toolbar, layerbar, workspace);
              element.append(shell);

              const { Timeline: TimelineCtor } = await import("vis-timeline/standalone");
              if (cancelled) return;

              const eventsById = new Map([...visible, ...yearFilteredEras].map((event) => [event.id, event] as const));
              const options: TimelineOptions = {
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
                  minorLabels: (value, scale) => formatAxisDate(value, selectedCalendar, scale),
                  majorLabels: (value, scale) => formatAxisDate(value, selectedCalendar, scale),
                },
              };
              if (visible.length >= 40) {
                options.cluster = { titleTemplate: "{count} events", showStipes: true, maxItems: 8 };
              }
              const groups = timelineGroups(visible);
              chart = new TimelineCtor(
                canvas,
                [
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
                ],
                groups,
                options,
              );
              // vis-timeline only pans when fitting a lone point. Reset its
              // range explicitly so Fit also recovers from a manual zoom.
              const pointWindow = yearFilteredEras.length === 0 ? singlePointWindow(visible) : null;
              const fit = (animate: boolean) => {
                const animation = animate ? { duration: 320, easingFunction: "easeInOutQuad" as const } : false;
                if (pointWindow) chart?.setWindow(pointWindow.start, pointWindow.end, { animation });
                else chart?.fit({ animation });
              };
              fit(false);
              if (selectedEventId) chart.setSelection([selectedEventId]);

              zoomInButton.onclick = () => chart?.zoomIn(0.4);
              zoomOutButton.onclick = () => chart?.zoomOut(0.4);
              fitButton.onclick = () => fit(true);

              chart.on("select", (properties) => {
                const selectedId = properties.items[0];
                const event = selectedId != null ? eventsById.get(String(selectedId)) : undefined;
                if (!event) {
                  selectedEventId = null;
                  for (const card of outline.querySelectorAll<HTMLButtonElement>(".timeline-event-card"))
                    card.classList.remove("is-selected");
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
                selectedEventId = null;
                chart?.setSelection([]);
                for (const card of outline.querySelectorAll<HTMLButtonElement>(".timeline-event-card"))
                  card.classList.remove("is-selected");
                detailPanel.replaceChildren(hint);
              });

              resizeObserver = new ResizeObserver(() => chart?.redraw());
              resizeObserver.observe(canvas);
            }

            if (scopedUndated.length > 0) {
              const note = document.createElement("div");
              note.className = "timeline-undated";
              const label = document.createElement("small");
              label.textContent = scopedEra
                ? t("Unplaced in this era")
                : scopedUndated.some((entry) => entry.relativeYear !== undefined)
                  ? t("Unplaced or relative items")
                  : t("Unplaced items");
              const list = document.createElement("div");
              list.className = "timeline-undated-list";
              for (const entry of scopedUndated) {
                const button = document.createElement("button");
                button.type = "button";
                button.textContent =
                  entry.relativeYear === undefined
                    ? entry.entity.name
                    : `${entry.entity.name} · ${relativeOffsetLabel(entry.relativeYear)}`;
                button.onclick = () => {
                  if (details) renderUndatedSelection(details, entry, source);
                };
                list.append(button);
              }
              note.append(label, list);
              shell.append(note);
            }
            if (!element.contains(shell)) element.append(shell);
          } catch (cause) {
            if (cancelled) return;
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
