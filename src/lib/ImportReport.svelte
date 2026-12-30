<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { attachmentSummary } from "./externalImportDisplay";
import { CircleCheck } from "@lucide/svelte";
import type { ExternalImportCommitReport } from "./project/client";
let { report, entityName }: { report: ExternalImportCommitReport; entityName: (id: string) => string } = $props();
let group = $state("");
let query = $state("");
let start = $state(0);
const pageSize = 50;
const rows = $derived.by(() => {
  const result: { category: string; title: string; detail: string }[] = [];
  function add(category: string, title: string, detail: string) {
    result.push({ category, title, detail });
  }
  for (const item of report.created) add("Created", item.sourcePath, entityName(item.entityId));
  for (const item of report.mapped)
    add("Mapped", item.sourcePath, entityName(item.entityId) + " · " + $ui("Existing text and fields kept"));
  for (const path of report.skippedSourcePaths) add("Skipped", path, $ui("Skipped by choice"));
  for (const item of report.assets)
    add("Attachments", item.sourcePath, item.filename + " → " + entityName(item.entityId));
  for (const item of report.relationships)
    add(
      "Relationships",
      item.relationshipType,
      entityName(item.sourceEntityId) + " → " + entityName(item.targetEntityId),
    );
  for (const item of report.fields)
    add("Fields", item.sourcePath, item.sourceKey + " → " + item.namespace + ":" + item.key);
  for (const item of report.unsupported) add("Unsupported", item.source_path, item.reason);
  for (const item of report.missingReferences) add("Missing links", item.sourcePath, item.target);
  for (const item of report.warnings) add("Warnings", item.sourcePath ?? item.code, item.message);
  // Source warnings also appear in the acknowledgement list.
  const warned = new Set(report.warnings.map((w) => JSON.stringify([w.code, w.sourcePath, w.message])));
  for (const item of report.diagnostics)
    if (!warned.has(JSON.stringify([item.code, item.source_path, item.message])))
      add("Diagnostics", item.source_path ?? item.code, item.message);
  return result;
});
const totals = $derived.by(() => {
  const counts = new Map<string, number>();
  for (const row of rows) counts.set(row.category, (counts.get(row.category) ?? 0) + 1);
  return counts;
});
const filtered = $derived.by(() => {
  const term = query.trim().toLowerCase();
  return rows.filter(
    (row) =>
      (!group || row.category === group) && (!term || (row.title + " " + row.detail).toLowerCase().includes(term)),
  );
});
</script>

<section aria-label={$ui("Import report")}>
  <header>
    <CircleCheck size={30} />
    <div>
      <h3>{report.source.display_name}</h3>
      <p>
        {$ui(
          "{0} · {1} created · {2} mapped to existing · {3} skipped",
          report.importer.name,
          report.created.length,
          report.mapped.length,
          report.skippedSourcePaths.length,
        )}
      </p>
      <p>
        {attachmentSummary(report.assets.length, report.reusedAssetCount, $ui)} ·
        {$ui(report.fields.length === 1 ? "{0} field" : "{0} fields", report.fields.length.toLocaleString())} ·
        {$ui(
          report.relationships.length === 1 ? "{0} relationship" : "{0} relationships",
          report.relationships.length.toLocaleString(),
        )}
      </p>
    </div>
  </header>
  {#if report.unsupported.length || report.missingReferences.length || report.warnings.length}
    <p class="attention">
      {$ui(
        report.unsupported.length === 1 ? "{0} unsupported item" : "{0} unsupported items",
        report.unsupported.length.toLocaleString(),
      )} ·
      {$ui(
        report.missingReferences.length === 1 ? "{0} missing reference" : "{0} missing references",
        report.missingReferences.length.toLocaleString(),
      )} ·
      {$ui(
        report.warnings.length === 1 ? "{0} acknowledged warning" : "{0} acknowledged warnings",
        report.warnings.length.toLocaleString(),
      )}
    </p>
  {/if}
  <div class="tools">
    <input
      type="search"
      aria-label={$ui("Search report")}
      placeholder={$ui("Search the import report")}
      value={query}
      oninput={(event) => {
        query = event.currentTarget.value;
        start = 0;
      }} />
    <select
      aria-label={$ui("Report category")}
      value={group}
      onchange={(event) => {
        group = event.currentTarget.value;
        start = 0;
      }}>
      <option value="">{$ui("All results ({0})", rows.length)}</option>
      {#each Array.from(totals) as [category, count]}<option value={category}
          >{$ui("{0} ({1})", $ui(category), count)}</option
        >{/each}
    </select>
  </div>
  {#key start + ":" + group + ":" + query}
    <div class="results">
      {#each filtered.slice(start, start + pageSize) as row}
        <div><span>{$ui(row.category)}</span><strong>{row.title}</strong><span>{row.detail}</span></div>
      {:else}<p>{$ui("No matching results")}</p>{/each}
    </div>
  {/key}
  <footer>
    <button type="button" disabled={!start} onclick={() => (start -= pageSize)}>{$ui("Previous")}</button>
    {$ui(
      "{0}–{1} of {2}",
      filtered.length ? start + 1 : 0,
      Math.min(start + pageSize, filtered.length),
      filtered.length,
    )}
    <button type="button" disabled={start + pageSize >= filtered.length} onclick={() => (start += pageSize)}
      >{$ui("Next")}</button>
  </footer>
</section>

<style>
section {
  display: flex;
  flex: 1;
  min-height: 0;
  flex-direction: column;
  width: min(900px, 100%);
  margin: auto;
  padding: 20px;
  gap: 12px;
  font-size: 13px;
  color: var(--ink-soft);
  overflow-wrap: anywhere;
}
header,
.tools,
footer {
  display: flex;
  align-items: center;
  gap: 12px;
}
header {
  color: var(--accent-dark);
}
header div {
  min-width: 0;
}
h3,
p {
  margin: 0;
}
h3 {
  font: 700 19px/1.3 var(--font-display, Georgia, serif);
  color: var(--ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
header p {
  margin-top: 4px;
  color: var(--ink-soft);
}
.attention {
  padding: 9px 12px;
  border-radius: 6px;
  background: var(--theme-warning-bg, #fff2d8);
  color: var(--theme-warning-text, #79571e);
}
input,
button,
select {
  --control-min-height: 34px;
  font: inherit;
  color: var(--ink);
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--canvas);
  padding: 8px 12px;
}
input {
  min-width: 0;
  flex: 1;
}
.results {
  flex: 1;
  overflow: auto;
  border: 1px solid var(--line);
  border-radius: 9px;
}
.results div {
  display: grid;
  grid-template-columns: 110px minmax(0, 1fr) minmax(0, 1.5fr);
  gap: 16px;
  padding: 12px;
  border-bottom: 1px solid var(--line);
  line-height: 1.5;
}
.results div:nth-child(odd) {
  background: var(--canvas);
}
.results strong {
  color: var(--ink);
}
.results p {
  padding: 15px;
}
footer {
  justify-content: space-between;
}
button {
  cursor: pointer;
}
button:disabled {
  opacity: 0.5;
  cursor: default;
}
</style>
