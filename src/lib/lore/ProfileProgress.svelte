<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { onMount } from "svelte";
import { formatCalendarDate, type CalendarDate } from "$lib/date";
import { CalendarDays, Pin, Pencil } from "@lucide/svelte";
import type { ProfileSequence } from "./profileHistory.ts";
import { fieldProgress, highlightExplanation, progressPlot, type OverviewField } from "./profileOverview.ts";

let {
  item,
  sequence,
  names,
  cutoff,
  onentry,
  oncustomize,
}: {
  item: OverviewField;
  sequence: ProfileSequence;
  names: ReadonlyMap<string, string>;
  cutoff?: CalendarDate | null;
  onentry?: (row: ProfileSequence[number]) => void;
  oncustomize?: (id: string) => void;
} = $props();

let showLater = $state(false);
let scroller = $state<HTMLDivElement>();
// Start at the selected end of a long history. Earlier entries remain scrollable.
onMount(() => {
  if (scroller) scroller.scrollLeft = scroller.scrollWidth;
});
const history = $derived(fieldProgress(item, sequence, cutoff));
const steps = $derived(history.filter((s) => showLater || !s.later));
const plot = $derived(progressPlot(item, steps));
const rule = $derived(highlightExplanation(item));
const labels = $derived([
  { date: $ui("Start"), reading: item.start },
  ...steps.map((s) => ({ date: formatCalendarDate(s.row.date), reading: s.after })),
]);
</script>

<section aria-label={$ui("{0} progression", item.field.name)}>
  <header>
    <div>
      <h4>{item.field.name}</h4>
      <p>{$ui("Starting value · {0}", item.start.text)}</p>
    </div>
    <strong class="score">{item.now.text}</strong>
  </header>
  {#if item.scale?.ranks}<p>{$ui("Ranks · {0}", item.scale.ranks.join(" → "))}</p>{/if}
  {#if rule}<p>{rule}</p>{/if}
  {#if item.field.pin}
    <p class="note">
      <Pin size={13} aria-hidden="true" />
      {$ui("Author pin · {0} · All dates", $ui(item.field.pin.kind))}{item.field.pin.note
        ? " — " + item.field.pin.note
        : ""}
    </p>
  {/if}
  {#if oncustomize}
    <button type="button" onclick={() => oncustomize?.(item.field.id)}
      ><Pencil size={13} aria-hidden="true" />
      {item.scale && item.field.kind !== "derived" ? $ui("Edit pin and rules") : $ui("Edit author pin")}</button>
  {/if}
  <div class="tools">
    <h5>{$ui("Progression")}</h5>
    {#if history.some((s) => s.later)}
      <label><input type="checkbox" bind:checked={showLater} />{$ui("Show later entries")}</label>
    {/if}
  </div>
  {#if plot}
    <div class="frame">
      <div class="axis" aria-hidden="true">
        {#if plot.max !== plot.min}<span>{item.scale?.ranks?.at(-1) ?? plot.max}</span><span
            >{item.scale?.ranks?.[0] ?? plot.min}</span>
        {:else}<span class="constant">{plot.max}</span>{/if}
      </div>
      <!-- The horizontal chart needs keyboard scrolling in a narrow pane. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="scroll"
        bind:this={scroller}
        role="region"
        aria-label={$ui("Progression chart, ordered by entry. Values listed below.")}
        tabindex="0">
        <div class="plot" style:min-width={labels.length * 76 + "px"} aria-hidden="true">
          <div class="grid">
            <svg width="100%" height="100%" viewBox="0 0 100 100" preserveAspectRatio="none">
              {#each plot.segments as segment}
                {#if segment.d}<path
                    d={segment.d}
                    stroke-dasharray={segment.later ? "5 4" : undefined}
                    vector-effect="non-scaling-stroke" />{/if}
              {/each}
            </svg>
            {#each plot.points as point}
              {#if point.y !== null}<i class:later={point.later} style:left={point.x + "%"} style:top={point.y + "%"}
                ></i
                >{/if}
            {/each}
          </div>
          <div class="labels">
            {#each labels as label}<span>{label.date}<b>{label.reading.text}</b></span>{/each}
          </div>
        </div>
      </div>
    </div>
    <small
      >{showLater
        ? $ui("Each step represents one entry, regardless of elapsed time. Dashed steps mark later entries.")
        : $ui("Each step represents one entry, regardless of elapsed time.")}</small>
  {/if}
  {#if steps.length}
    <ol>
      {#each steps as step (step.row.change.id)}
        {@const event = step.row.change.value.eventId}
        {@const source = event ? (names.get(event) ?? $ui("Timeline event")) : $ui("Manual")}
        <li>
          <div class="transition">
            <span
              ><CalendarDays size={13} aria-hidden="true" />
              {formatCalendarDate(step.row.date)} · {step.row.date.calendar}
              {#if step.later}<b> · {$ui("Later")}</b>{/if}
            </span>
            <strong>{step.before.text} → {step.after.text}</strong>
          </div>
          <div class="source">
            {#if onentry}<button
                type="button"
                aria-label={$ui(
                  "Edit {0} entry on {1} · {2} to {3}",
                  source,
                  formatCalendarDate(step.row.date),
                  step.before.text,
                  step.after.text,
                )}
                onclick={() => onentry?.(step.row)}>{$ui("{0} · Edit entry", source)}</button
              >{:else}<b>{source}</b>{/if}
            {#if step.row.change.value.reason}<span>{step.row.change.value.reason}</span>{/if}
          </div>
        </li>
      {/each}
    </ol>
  {:else}<p>{$ui("No changes to this field in this view.")}</p>{/if}
</section>

<style>
section {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  line-height: 1.45;
}
header,
.tools,
.transition,
.source,
label,
button {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
header,
.tools,
.transition {
  justify-content: space-between;
}
h4,
h5,
p,
ol {
  margin: 0;
}
h4,
.score {
  font: 500 22px/1.2 var(--font-display, Georgia, serif);
}
h5 {
  font-size: 13px;
}
.tools {
  margin-top: 7px;
}
p,
small,
.source {
  color: var(--ink-soft);
  font-size: 12px;
}
.note {
  border-left: 2px solid var(--accent);
  padding: 5px 10px;
  background: var(--surface-muted);
}
button {
  cursor: pointer;
  color: var(--ink);
  font: inherit;
  min-height: 30px;
  border-radius: 7px;
  background: var(--surface);
  border: 1px solid var(--line-strong);
  padding: 4px 8px;
  justify-self: start;
  overflow-wrap: anywhere;
}
button:hover {
  background: var(--surface-muted);
}
.frame {
  display: grid;
  grid-template-columns: fit-content(26%) minmax(0, 1fr);
  gap: 10px;
  border: 1px solid var(--line);
  background: var(--surface-muted);
  border-radius: 10px;
  padding: 10px;
}
.axis,
.labels {
  font-size: 11px;
  color: var(--ink-soft);
}
.axis {
  height: 124px;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  text-align: right;
}
.constant {
  margin: auto 0;
}
.scroll {
  overflow-x: auto;
}
.plot {
  padding-top: 9px;
}
.grid {
  position: relative;
  height: 106px;
  border-block: 1px solid var(--line-strong);
  background: linear-gradient(transparent calc(50% - 1px), var(--line) 50%, transparent calc(50% + 1px));
}
svg {
  display: block;
  overflow: visible;
}
path {
  fill: none;
  stroke: var(--accent);
  stroke-width: 2.25;
}
i {
  position: absolute;
  width: 9px;
  height: 9px;
  transform: translate(-50%, -50%);
  border-radius: 50%;
  border: 2px solid var(--accent);
  background: var(--surface);
}
i.later {
  border-radius: 0;
}
.labels {
  margin: 13px 0 5px;
  display: grid;
  grid-auto-columns: minmax(0, 1fr);
  grid-auto-flow: column;
  text-align: center;
}
.labels span {
  padding: 0 4px;
}
.labels b {
  display: block;
  color: var(--ink);
  font-size: 12px;
}
ol {
  list-style: none;
  padding: 0;
}
li {
  border-top: 1px solid var(--line);
  padding: 10px 0;
}
.source {
  margin-top: 4px;
}
.transition span,
.source {
  overflow-wrap: anywhere;
}
.transition :global(svg),
.note :global(svg) {
  vertical-align: -2px;
}
</style>
