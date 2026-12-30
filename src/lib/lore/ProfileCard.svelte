<script lang="ts">
import { profileComponentCopy } from "../i18n/profile-copy.ts";
import { ui } from "$lib/i18n/ui";
import { tick } from "svelte";
import { ArrowLeft, ChevronRight, Pin, ChartNoAxesColumn, List } from "@lucide/svelte";
import {
  compareCalendarDates,
  formatCalendarDate,
  GREGORIAN_CALENDAR_ID,
  parseCalendarDate,
  type CalendarDate,
} from "$lib/date";
import DateEditor from "$lib/date/DateEditor.svelte";
import * as calendarCache from "$lib/chronology/calendarCache";
import { profileCardRows, profileCardSummary, type ProfileDocument } from "./profile.ts";
import { profileAt, type ProfileSequence } from "./profileHistory.ts";
import { overviewFields, overviewGroups, type OverviewField } from "./profileOverview.ts";
import { profilePresetLabel, type LoadedProfilePreset } from "./profilePresets.ts";
import { isCustomPresetOrigin } from "./profilePresetSeed.ts";
import ProfileProgress from "./ProfileProgress.svelte";
import ProfileValueEditor from "./ProfileValueEditor.svelte";

let {
  profile,
  baseline,
  sequence = [],
  names = new Map(),
  asOfLabel = "",
  cutoff,
  presets = [],
  detailed = false,
  onentry,
  oncustomize,
}: {
  profile: ProfileDocument;
  baseline?: ProfileDocument;
  sequence?: ProfileSequence;
  names?: ReadonlyMap<string, string>;
  asOfLabel?: string;
  cutoff?: CalendarDate | null;
  presets?: LoadedProfilePreset[];
  detailed?: boolean;
  onentry?: (row: ProfileSequence[number]) => void;
  oncustomize?: (id: string) => void;
} = $props();

let selected = $state("");
let expanded = $state(false);
let allHighlights = $state(false);
let list = $state(false);
let compare = $state<"start" | "date" | "off">("start");
let since = $state<CalendarDate | null>(null);
let calendar = $state(GREGORIAN_CALENDAR_ID);
let invalid = $state(false);
let back = $state<HTMLButtonElement>();
let root: HTMLElement;
let originControl: string | undefined;
let viewButton = $state<HTMLButtonElement>();
const start = $derived(baseline ?? profile);
const dated = $derived(cutoff !== null && sequence.length > 0);
const tooLate = $derived(!!(since && cutoff && compareCalendarDates(since, cutoff) > 0));
const comparison = $derived(
  !dated || !detailed || compare === "off"
    ? undefined
    : compare === "start"
      ? start
      : since && !invalid && !tooLate
        ? profileAt(start, sequence, since)
        : undefined,
);
const items = $derived(overviewFields(profile, start, comparison));
const active = $derived(items.find((i) => i.field.id === selected));
const origin = $derived(
  profile.presetOrigin && !isCustomPresetOrigin(profile.presetOrigin)
    ? profilePresetLabel(profile.presetOrigin, presets)
    : "",
);
const summary = $derived(new Set(profileCardSummary(profileCardRows(profile)).map((r) => r.id)));
const recorded = $derived(
  new Set(
    sequence.flatMap((row) =>
      cutoff === null || (cutoff && compareCalendarDates(row.date, cutoff) > 0)
        ? []
        : row.change.value.patches.map((p) => p.componentId),
    ),
  ),
);
const visible = $derived(
  items.filter(
    (i) =>
      !!(i.scale && !i.scale.ranks) ||
      i.field.kind === "derived" ||
      i.now.set ||
      i.start.set ||
      i.prior?.set ||
      recorded.has(i.field.id) ||
      i.field.kind === "trait" ||
      i.field.pin,
  ),
);
const shortlist = $derived(visible.filter((i) => summary.has(i.field.id)).slice(0, 4));
const compactItems = $derived(shortlist.length ? shortlist : visible.slice(0, 4));
const shown = $derived(expanded ? items : detailed ? visible : compactItems);
const groups = $derived(overviewGroups(shown));
const highlights = $derived([
  { title: "Strengths", rows: items.filter((i) => i.highlight === "Strength") },
  { title: "Weaknesses", rows: items.filter((i) => i.highlight === "Weakness") },
]);
const pins = $derived(items.filter((i) => i.field.pin));
const limitHighlights = $derived(!detailed && (pins.length > 3 || highlights.some((g) => g.rows.length > 3)));
const limit = $derived(limitHighlights && !allHighlights ? 3 : undefined);

async function inspect(item: OverviewField, button: HTMLButtonElement) {
  originControl = button.dataset.source;
  selected = item.field.id;
  await tick();
  back?.focus();
}
async function closeDetail() {
  const id = selected;
  selected = "";
  await tick();
  const buttons = Array.from(root.querySelectorAll<HTMLButtonElement>("button[data-score]")).filter(
    (b) => b.dataset.score === id,
  );
  (buttons.find((b) => b.dataset.source === originControl) ?? buttons[0] ?? viewButton)?.focus();
}
</script>

{#snippet measure(item: OverviewField)}
  {@const field = item.field}
  {@const displayName = profileComponentCopy(profile.presetOrigin, field.id, field.name)}
  <button
    class="measure"
    class:scaled={!!item.scale}
    type="button"
    data-score={field.id}
    aria-label={$ui("View progression for {0}, {1}", displayName, item.now.text) +
      (item.scale
        ? $ui(
            ", scale {0}",
            item.scale.ranks
              ? item.scale.ranks.map((r) => profileComponentCopy(profile.presetOrigin, field.id, r)).join(", ")
              : $ui("{0} to {1}", item.scale.min, item.scale.max),
          )
        : "") +
      (item.highlight ? $ui(", {0}", item.highlight === "Strength" ? $ui("Strength") : $ui("Weakness")) : "") +
      (dated ? $ui(", starting value {0}", item.start.text) : "") +
      (item.prior ? $ui(", compared with {0}", item.prior.text) : "")}
    onclick={(e) => inspect(item, e.currentTarget)}>
    <span class="name">{displayName}</span>
    {#if item.scale}
      <span
        class="track"
        class:ranked={!!item.scale.ranks}
        style:gap={item.scale?.ranks ? "min(3px, " + 40 / item.scale.ranks.length + "%)" : undefined}
        class:strength={item.highlight === "Strength"}
        class:weakness={item.highlight === "Weakness"}
        aria-hidden="true">
        {#if item.scale.ranks}
          {#each item.scale.ranks as rank, index}
            <i
              title={profileComponentCopy(profile.presetOrigin, field.id, rank)}
              class:filled={item.now.score !== null && index < item.now.score}
              class:marked={dated && index + 1 === item.start.score}></i>
          {/each}
        {:else}
          {#if item.percent !== null}<i class="filled" style:width={item.percent + "%"}></i>{/if}
          {#if dated && item.marker !== null}<span class="mark" style:left={item.marker + "%"}></span>{/if}
        {/if}
      </span>
    {/if}
    <span class="value" class:unset={!item.now.set}
      >{item.now.text}
      {#if item.prior && item.prior.text !== item.now.text}
        <small
          >{item.delta === null
            ? $ui("was {0}", item.prior.text)
            : item.scale?.ranks
              ? Math.abs(item.delta) === 1
                ? $ui("{0} rank", (item.delta > 0 ? "+" : "") + item.delta)
                : $ui("{0} ranks", (item.delta > 0 ? "+" : "") + item.delta)
              : (item.delta > 0 ? "+" : "") + item.delta}</small>
      {/if}
    </span>
    <ChevronRight size={14} aria-hidden="true" />
  </button>
{/snippet}

<section bind:this={root} class="profile-card" class:compact={!detailed} aria-label={$ui("Profile")}>
  <header>
    <div>
      <strong>{asOfLabel || $ui("Profile")}</strong>
      {#if origin}<span class="muted">{origin}</span>{/if}
    </div>
    {#if !active && items.length}
      <button type="button" bind:this={viewButton} onclick={() => (list = !list)}>
        {#if list}<ChartNoAxesColumn size={14} aria-hidden="true" />{$ui("Visual overview")}{:else}<List
            size={14}
            aria-hidden="true" />{$ui("Text list")}{/if}
      </button>
    {/if}
  </header>
  {#if active}
    <button class="back" bind:this={back} type="button" onclick={closeDetail}
      ><ArrowLeft size={14} aria-hidden="true" />{$ui("Back to overview")}</button>
    {#key JSON.stringify(cutoff)}
      <ProfileProgress item={active} {sequence} {names} {cutoff} {onentry} {oncustomize} />
    {/key}
  {:else if list}
    <ProfileValueEditor {profile} readonly onchange={() => {}} />
  {:else}
    <div class="highlights">
      {#each highlights as group}
        {#if group.rows.length}
          <section class:strength={group.title === "Strengths"} class:weakness={group.title === "Weaknesses"}>
            <h4>
              {group.title === "Strengths" ? $ui("Strengths") : $ui("Weaknesses")} <span>{$ui("· Score rules")}</span>
            </h4>
            <div class="chips">
              {#each group.rows.slice(0, limit) as item}
                <button
                  type="button"
                  data-score={item.field.id}
                  data-source="highlight"
                  onclick={(e) => inspect(item, e.currentTarget)}
                  >{profileComponentCopy(profile.presetOrigin, item.field.id, item.field.name)}<b>{item.now.text}</b
                  ></button>
              {/each}
            </div>
          </section>
        {/if}
      {/each}
      {#if pins.length}
        <section class="pins">
          <h4><Pin size={13} aria-hidden="true" /> {$ui("Author pins")} <span>{$ui("· All dates")}</span></h4>
          <div class="chips">
            {#each pins.slice(0, limit) as item}
              <button
                type="button"
                data-score={item.field.id}
                data-source="pin"
                onclick={(e) => inspect(item, e.currentTarget)}
                >{profileComponentCopy(profile.presetOrigin, item.field.id, item.field.name)} · {item.field.pin
                  ?.kind === "strength"
                  ? $ui("strength")
                  : $ui("weakness")}</button>
            {/each}
          </div>
        </section>
      {/if}
    </div>
    {#if limitHighlights}
      <button type="button" class="more" aria-expanded={allHighlights} onclick={() => (allHighlights = !allHighlights)}
        >{allHighlights ? $ui("Show fewer highlights") : $ui("Show all highlights")}</button>
    {/if}
    {#if detailed && !items.some((i) => i.field.bands || i.field.pin) && items.length}
      <p class="hint">{$ui("Select a field to see its history, pin a strength or weakness, or set score rules.")}</p>
    {/if}
    {#if dated}
      <div class="compare">
        {#if shown.some((i) => i.scale && i.marker !== null)}<span class="muted"
            ><i class="key"></i> {$ui("Starting value")}</span
          >{/if}
        {#if detailed}
          <label
            >{$ui("Compare with")}
            <select
              aria-label={$ui("Compare with")}
              value={compare}
              onchange={(event) => (compare = event.currentTarget.value as typeof compare)}>
              <option value="start">{$ui("Starting values")}</option><option value="date">{$ui("Another date")}</option
              ><option value="off">{$ui("No comparison")}</option>
            </select>
          </label>
        {/if}
      </div>
      {#if detailed && compare === "date"}
        <DateEditor
          label={$ui("Compare since")}
          value={since}
          calendars={calendarCache.snapshot().entities}
          calendar={calendarCache.getDefinition(calendar)}
          selectedCalendarId={calendar}
          onChange={(next) => (since = parseCalendarDate(next))}
          onClear={() => (since = null)}
          onSelectCalendar={(id) => {
            calendar = id;
            if (since) since = { ...since, calendar: id };
          }}
          onInvalidChange={(bad) => (invalid = bad)} />
        {#if tooLate}<p role="alert">
            {$ui("Choose a comparison date on or before {0}.", formatCalendarDate(cutoff))}
          </p>{/if}
      {/if}
    {/if}
    {#each groups as group}
      <section class="group">
        <h4>
          {$ui(group.title)}
          {#if group.scale}
            <span
              >{group.scale.ranks?.length
                ? profileComponentCopy(profile.presetOrigin, group.rows[0].field.id, group.scale.ranks[0])
                : group.scale.min} – {group.scale.ranks?.length
                ? profileComponentCopy(profile.presetOrigin, group.rows[0].field.id, group.scale.ranks.at(-1)!)
                : group.scale.max}</span>
          {/if}
        </h4>
        {#each group.rows as item (item.field.id)}{@render measure(item)}{/each}
      </section>
    {:else}
      <p class="hint">{$ui("No profile values yet.")}</p>
    {/each}
    {#if items.length > (detailed ? visible : compactItems).length}
      <button class="more" type="button" aria-expanded={expanded} onclick={() => (expanded = !expanded)}>
        {expanded ? "Show fewer fields" : "Show all fields (" + items.length + ")"}
      </button>
    {/if}
  {/if}
</section>

<style>
.profile-card {
  container-type: inline-size;
  min-width: 0;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  color: var(--ink);
  overflow-wrap: anywhere;
  --tone: var(--accent);
}
.compact {
  border-top: 1px solid var(--line);
  margin-top: 12px;
  padding: 12px 0;
  font-size: 12px;
}
header,
header > div,
.compare,
.compare label,
h4,
.chips,
button {
  display: flex;
  gap: 7px;
  align-items: center;
  flex-wrap: wrap;
}
header,
.compare,
.group h4 {
  justify-content: space-between;
}
header {
  margin-bottom: 12px;
}
header > div {
  min-width: 0;
}
.muted,
.hint,
h4 span {
  font-weight: 400;
  color: var(--ink-soft);
  font-size: 12px;
}
.hint {
  line-height: 1.5;
  margin: 8px 0;
}
button,
select {
  --control-min-height: 30px;
  font: inherit;
  color: inherit;
  background: var(--surface);
  border: 1px solid var(--line-strong);
  cursor: pointer;
  min-height: var(--control-min-height);
  border-radius: 7px;
  padding: 5px 8px;
  max-width: 100%;
  text-align: left;
}
button:hover {
  background: var(--surface-muted);
  border-color: var(--accent);
}
button:focus-visible,
select:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}
header button,
.more,
.back {
  font-size: 12px;
}
.back {
  margin-bottom: 12px;
}
.highlights {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(240px, 100%), 1fr));
  gap: 9px;
}
.highlights:empty {
  display: none;
}
.highlights section {
  border: 1px solid var(--line);
  border-radius: 10px;
  background: color-mix(in srgb, var(--tone) 6%, var(--surface));
  padding: 10px 12px;
}
.strength {
  --tone: var(--accent);
}
.weakness {
  --tone: var(--danger);
}
.highlights h4 {
  margin-bottom: 8px;
}
.highlights h4::before {
  content: "";
  height: 12px;
  width: 3px;
  border-radius: 3px;
  background: var(--tone);
}
.pins {
  --tone: var(--ink-soft);
  grid-column: 1/-1;
}
.chips button {
  font-size: 12px;
  overflow-wrap: anywhere;
}
h4 {
  margin: 0;
  font-size: 13px;
}
.compare {
  margin: 12px 0;
  font-size: 12px;
}
.key {
  display: inline-block;
  height: 12px;
  width: 3px;
  border-radius: 1px;
  vertical-align: -2px;
  background: var(--ink);
  margin: 0 4px;
}
.group {
  margin-top: 12px;
}
.group h4 {
  border-bottom: 1px solid var(--line);
  padding: 5px 4px 8px;
}
.measure {
  width: 100%;
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.3fr) 14px;
  gap: 12px;
  padding: 8px 4px;
  border-color: transparent;
  background: transparent;
  align-items: center;
  min-height: 37px;
}
.measure.scaled {
  grid-template-columns: minmax(90px, 1fr) minmax(0, 2fr) minmax(50px, 1fr) 14px;
}
.measure :global(svg) {
  color: var(--ink-soft);
}
.value {
  text-align: right;
  font-weight: 650;
  min-width: 0;
}
.value small {
  display: inline-block;
  margin-left: 5px;
  color: var(--ink-soft);
  font-size: 12px;
  font-weight: 500;
}
.unset {
  color: var(--ink-soft);
  font-weight: 400;
}
.track {
  position: relative;
  display: flex;
  gap: 3px;
  min-width: 0;
  height: 9px;
  --tone: color-mix(in srgb, var(--ink-soft) 78%, var(--surface));
}
.track.strength {
  --tone: var(--accent);
}
.track.weakness {
  --tone: var(--danger);
}
.track:not(.ranked),
.track i {
  border-radius: 4px;
  background: var(--line);
}
.track.ranked i {
  flex: 1;
  min-width: 0;
}
.track i.filled {
  background: var(--tone);
}
.mark,
.marked:after {
  position: absolute;
  display: block;
  top: -3px;
  width: 3px;
  height: 15px;
  box-shadow: 0 0 0 1px var(--surface);
  background: var(--ink);
  border-radius: 2px;
  transform: translateX(-50%);
}
.marked {
  position: relative;
}
.marked:after {
  content: "";
  left: 50%;
}
.more {
  width: 100%;
  justify-content: center;
  margin-top: 10px;
}
[role="alert"] {
  color: var(--danger);
}
@container (max-width:460px) {
  .measure,
  .measure.scaled {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 14px;
    gap: 7px;
  }
  .track {
    grid-column: 1/-1;
    grid-row: 2;
  }
  .name {
    grid-column: 1;
    grid-row: 1;
  }
  .value {
    grid-column: 2;
    grid-row: 1;
  }
  .measure :global(svg) {
    grid-column: 3;
    grid-row: 1;
  }
}
</style>
