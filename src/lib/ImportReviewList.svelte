<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { tick } from "svelte";
import { Search, FileText, Paperclip, AlertTriangle, FileQuestion, ChevronLeft, ChevronRight } from "@lucide/svelte";
import { filterRows, filters, type ReviewFilter, type ReviewRow, type BulkChange } from "./externalImportReview";
import type { ImportEntityTypeChoice } from "./externalImport";

let {
  rows,
  selected,
  types,
  onSelect,
  onApply,
  loading,
}: {
  rows: ReviewRow[];
  selected: number;
  types: ImportEntityTypeChoice[];
  onSelect: (offset: number) => void;
  onApply: (ids: string[], change: BulkChange) => void;
  loading: boolean;
} = $props();
const icons = { object: FileText, asset: Paperclip, unsupported: FileQuestion, diagnostic: AlertTriangle };
const size = 50;
let query = $state("");
let filter = $state<ReviewFilter>("all");
let start = $state(0);
let checked = $state<string[]>([]);
let operation = $state("");
let scroller = $state<HTMLDivElement>();
let filtered = $derived(filterRows(rows, filter, query));
let matchedIds = $derived(filtered.flatMap((row) => (row.objectId ? [row.objectId] : [])));
let selectedIds = $derived(new Set(checked));
let offset = $derived(Math.min(start, Math.max(0, Math.floor((filtered.length - 1) / size) * size)));
let visible = $derived(filtered.slice(offset, offset + size));
let labels = $derived(new Map(types.map((type) => [type.id, type.label])));
let allChecked = $derived(matchedIds.length > 0 && matchedIds.every((id) => selectedIds.has(id)));
let hidden = $derived(checked.length - matchedIds.filter((id) => selectedIds.has(id)).length);

function clearSelection() {
  checked = [];
  operation = "";
}
function page(next: number) {
  start = next;
  if (scroller) scroller.scrollTop = 0;
}
function changeFilter(next: ReviewFilter, text: string) {
  filter = next;
  query = text;
  clearSelection();
  page(0);
}
export function reveal(target: number) {
  changeFilter("all", "");
  page(Math.floor(target / size) * size);
  void tick().then(() => scroller?.querySelector(".row.active")?.scrollIntoView?.({ block: "nearest" }));
}
function apply() {
  if (!operation || !checked.length || hidden) return;
  if (operation.startsWith("type:")) onApply(checked, { action: "type", entityType: operation.slice(5) });
  else if (operation === "create" || operation === "skip" || operation === "default")
    onApply(checked, { action: operation });
  clearSelection();
}
function status(row: ReviewRow) {
  if (row.kind !== "object") return $ui(filters[row.kind]);
  if (row.missingTarget) return $ui("Select a target");
  if (row.action === "skip") return $ui("Skip");
  if (row.action === "map_to_existing") return $ui("Map to existing");
  if (row.duplicates?.length && !row.explicit) return $ui("Duplicate");
  if (row.needsType) return $ui("Needs a type");
  return $ui("Create · {0}", labels.get(row.entityType ?? "") ?? row.entityType);
}
</script>

<section aria-label={$ui("Staged items")}>
  <div class="tools">
    <label class="search"
      ><Search size={15} /><input
        type="search"
        aria-label={$ui("Search staged items")}
        placeholder={$ui("Search titles, paths or tags")}
        value={query}
        oninput={(event) => changeFilter(filter, event.currentTarget.value)} /></label>
    <select
      aria-label={$ui("Filter staged items")}
      value={filter}
      onchange={(event) => changeFilter(event.currentTarget.value as ReviewFilter, query)}>
      {#each Object.entries(filters) as [key, label]}<option value={key}>{$ui(label)}</option>{/each}
    </select>
    <div class="select-line">
      {#if matchedIds.length}
        <label
          ><input
            type="checkbox"
            checked={allChecked}
            indeterminate={checked.length > 0 && !allChecked}
            onchange={() => {
              if (allChecked) clearSelection();
              else checked = matchedIds.slice();
            }} />{$ui(
            matchedIds.length === 1 ? "Select all {0} document" : "Select all {0} documents",
            matchedIds.length,
          )}</label>
      {:else}<span>{$ui(filtered.length === 1 ? "{0} match" : "{0} matches", filtered.length)}</span>{/if}
      {#if query || filter !== "all"}<button type="button" onclick={() => changeFilter("all", "")}
          >{$ui("Clear filter")}</button
        >{/if}
    </div>
    {#if checked.length}
      <div class="batch">
        <div class="select-line">
          <strong>{$ui("{0} selected", checked.length)}</strong><button type="button" onclick={clearSelection}
            >{$ui("Clear selection")}</button>
        </div>
        {#if hidden}<span>{$ui("Selection changed. Clear it and select matching items again.")}</span>{:else}
          <div class="actions">
            <select
              aria-label={$ui("Bulk action")}
              value={operation}
              onchange={(event) => (operation = event.currentTarget.value)}>
              <option value="">{$ui("Choose an action")}</option>
              <option value="skip">{$ui("Skip selected")}</option>
              <option value="create">{$ui("Create new entities")}</option>
              <option value="default">{$ui("Reset import action")}</option>
              <optgroup label={$ui("Set item type")}>
                {#each types as type}<option value={"type:" + type.id}>{type.moduleName} · {type.label}</option>{/each}
              </optgroup>
            </select>
            <button class="apply" type="button" disabled={!operation} onclick={apply}>{$ui("Apply")}</button>
          </div>
          {#if operation === "create"}<span>{$ui("Creates a new entity even for previously imported documents.")}</span>
          {:else if operation.startsWith("type:")}<span
              >{$ui("Overrides broader type mappings. Skip and map decisions stay unchanged.")}</span
            >{/if}
        {/if}
      </div>
    {/if}
  </div>
  <div class="rows" bind:this={scroller}>
    {#each visible as row (row.offset)}
      {@const Icon = icons[row.kind]}
      <div class="row" class:active={selected === row.offset}>
        {#if row.objectId}
          <input
            type="checkbox"
            aria-label={$ui("Select {0}", row.path)}
            checked={selectedIds.has(row.objectId)}
            onchange={(event) => {
              checked = event.currentTarget.checked
                ? [...checked, row.objectId!]
                : checked.filter((id) => id !== row.objectId);
            }} />
        {:else}<Icon size={15} />{/if}
        <button
          type="button"
          aria-current={selected === row.offset ? "true" : undefined}
          onclick={() => onSelect(row.offset)}
          title={row.path}>
          <strong>{row.title}</strong><small>{row.path}</small>
          <span
            class:attention={row.needsType ||
              row.hasDiagnostics ||
              row.missingTarget ||
              (!row.explicit && row.duplicates?.length) ||
              row.kind === "diagnostic" ||
              row.kind === "unsupported"}
            >{status(row)}{row.unresolved ? $ui(" · Link issues") : ""}{row.hasDiagnostics
              ? $ui(" · Diagnostics")
              : ""}</span>
        </button>
      </div>
    {:else}
      <p>
        {loading
          ? $ui("Preparing preview…")
          : rows.length
            ? $ui("No items match. Try another search or filter.")
            : $ui("This source contains no items.")}
      </p>
    {/each}
  </div>
  <div class="pager">
    <button type="button" disabled={!offset} aria-label={$ui("Previous page")} onclick={() => page(offset - size)}
      ><ChevronLeft size={16} /></button>
    {#if selected >= 0 && !checked.length && !visible.some((row) => row.offset === selected)}
      <button type="button" onclick={() => reveal(selected)}>{$ui("Show current item")}</button>
    {/if}
    <span aria-live="polite"
      >{$ui("{0}–{1} of {2}", filtered.length ? offset + 1 : 0, offset + visible.length, filtered.length)}</span>
    <button
      type="button"
      disabled={offset + size >= filtered.length}
      aria-label={$ui("Next page")}
      onclick={() => page(offset + size)}><ChevronRight size={16} /></button>
  </div>
</section>

<style>
section {
  min-height: 0;
  min-width: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--line);
  background: var(--canvas);
  color: var(--ink-soft);
  font-size: 12px;
}
.tools,
.batch {
  display: grid;
  gap: 8px;
  padding: 12px;
  border-bottom: 1px solid var(--line);
  grid-template-columns: minmax(0, 1fr);
}
.tools {
  max-height: 65%;
  overflow: auto;
  flex: none;
}
.actions,
.select-line,
.pager,
.search,
label {
  display: flex;
  align-items: center;
  gap: 7px;
}
.select-line,
.pager {
  justify-content: space-between;
  font-size: 11px;
}
input[type="checkbox"] {
  accent-color: var(--accent-dark);
  margin: 0;
  cursor: pointer;
}
button,
select,
input {
  color: inherit;
  font: inherit;
}
button {
  border: 0;
  background: none;
  cursor: pointer;
  color: var(--accent-dark);
  font-weight: 650;
  padding: 2px;
}
button:hover:not(:disabled) {
  text-decoration: underline;
}
button:disabled {
  opacity: 0.45;
  cursor: default;
}
.search,
select,
.apply,
.pager button {
  --control-min-height: 32px;
  min-width: 0;
  padding: 7px 9px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
}
.search:focus-within {
  outline: 2px solid var(--accent);
}
.search input {
  border: 0;
  outline: 0;
  background: transparent;
  min-width: 0;
  flex: 1;
  padding: 0;
  color: var(--ink);
}
select {
  width: 100%;
  color: var(--ink);
}
.actions select {
  --control-min-height: 30px;
}
.batch {
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--surface);
  font-size: 11px;
  padding: 8px;
}
.apply {
  color: white;
  background: var(--accent-dark);
}
.rows {
  min-height: 90px;
  overflow: auto;
  flex: 1;
}
.row {
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr);
  gap: 10px;
  align-items: center;
  padding: 0 12px;
  border-bottom: 1px solid var(--line);
}
.row:hover {
  background: var(--surface-muted);
}
.row.active {
  background: var(--surface);
  box-shadow: inset 3px 0 var(--accent);
}
.row button {
  display: grid;
  gap: 3px;
  min-width: 0;
  padding: 10px 0;
  text-align: left;
  font-weight: 500;
  grid-template-columns: minmax(0, 1fr);
}
.row button:hover:not(:disabled) {
  text-decoration: none;
}
.row strong,
.row small,
.row span {
  white-space: nowrap;
  text-overflow: ellipsis;
  overflow: hidden;
}
.row strong {
  color: var(--ink);
  font-size: 13px;
}
.row small,
p {
  color: var(--ink-soft);
  font-size: 11px;
}
.row span {
  font-size: 11px;
  font-weight: 600;
}
.attention {
  color: var(--theme-warning-text, #89530d);
}
p {
  padding: 10px 14px;
}
.pager {
  padding: 8px 12px;
  border-top: 1px solid var(--line);
}
.pager button {
  display: flex;
  padding: 4px;
}
</style>
