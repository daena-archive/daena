<script lang="ts">
import { tick, untrack } from "svelte";
import type { AiEvidence } from "../project/types.ts";
import { sourceLocation, inspectSources, type SourceStatus, type EvidenceReader } from "./evidence.ts";

let {
  evidence,
  reader,
  refreshToken,
}: {
  refreshToken?: string;
  evidence: AiEvidence;
  reader: EvidenceReader;
} = $props();

let statuses = $state<SourceStatus[]>([]);
let checking = $state(false);
let revision = 0;
let selected = $state<number | null>(null);
let viewer = $state<HTMLPreElement>();
async function show(index: number) {
  selected = index;
  await tick();
  if (!viewer || selected !== index) return;
  viewer.focus();
  const mark = viewer.querySelector("mark");
  viewer.scrollTop = mark ? Math.max(0, mark.offsetTop - viewer.clientHeight / 3) : 0;
}
async function refresh(snapshot: AiEvidence) {
  const current = ++revision;
  checking = true;
  const results = await inspectSources(snapshot.sources, reader);
  if (current === revision) {
    statuses = results;
    checking = false;
  }
}
$effect(() => {
  void evidence;
  selected = null;
  statuses = [];
});
$effect(() => {
  // Returning to a pooled Writing tab need not fire a window focus event.
  void refreshToken;
  const snapshot = evidence;
  untrack(() => void refresh(snapshot));
  return () => {
    revision++;
  };
});
const stale = $derived(statuses.filter((s) => s.status === "Changed" || s.status === "Missing").length);
</script>

<svelte:window onfocus={() => void refresh(evidence)} />
<section aria-label="Proposal sources">
  {#if evidence.lexicalFallback}<p>Keyword search only. Semantic search was unavailable.</p>{/if}
  {#if stale}<p role="status">
      {stale}
      {stale === 1 ? "source has" : "sources have"} changed or disappeared. Review the original excerpts before accepting.
    </p>{/if}
  <details
    ontoggle={(event) => {
      if (event.currentTarget.open && !checking) void refresh(evidence);
    }}>
    <summary
      >Sources ({evidence.sources.length}){evidence.hybrid ? " · Hybrid search" : ""}{evidence.omitted
        ? " · " + evidence.omitted + (evidence.omitted === 1 ? " passage omitted" : " passages omitted")
        : ""}</summary>
    {#if evidence.omittedSources}<p>
        {evidence.omittedSources}
        {evidence.omittedSources === 1 ? "source was" : "sources were"} left out entirely.
      </p>{/if}
    {#if evidence.sources.length}
      <div class="tools">
        <span>Excerpts sent with this request</span>
        <button type="button" disabled={checking} onclick={() => void refresh(evidence)}
          >{checking ? "Checking…" : "Check again"}</button>
      </div>
      {#if selected !== null && statuses[selected]}
        {@const index = selected}
        {@const source = evidence.sources[index]}
        {@const status = statuses[index]}
        {@const fragment = sourceLocation(source, status, evidence.excerpts[index])}
        <div class="tools">
          <button type="button" onclick={() => (selected = null)}>Back to excerpts</button>
          <button type="button" disabled={index === 0} onclick={() => void show(index - 1)}>Previous</button>
          <button type="button" disabled={index + 1 === evidence.sources.length} onclick={() => void show(index + 1)}
            >Next</button>
        </div>
        <strong
          >{index + 1} / {evidence.sources.length} · {status.name} · {checking
            ? "Checking…"
            : status.status}{fragment.line ? " · Line " + fragment.line : ""}</strong>
        <p>{source.canonicalPath}</p>
        {#if status.status === "Changed"}<p>
            Current version shown below. The cited excerpt belongs to an older revision.
          </p>{/if}
        <pre bind:this={viewer} tabindex="-1" aria-label="Source text">{fragment.before}{#if fragment.highlight}<mark
              >{fragment.highlight}</mark
            >{/if}{fragment.after}</pre>
        {#if status.status !== "Current"}<p>Original excerpt</p>
          <pre>{evidence.excerpts[index]}</pre>{/if}
      {:else}
        <ol>
          {#each evidence.sources as source, i}
            {@const status = statuses[i]}
            <li>
              <div class="tools">
                <strong>{status?.name || source.canonicalPath || "Source"} · {source.sourceKind}</strong>
                <span class:stale={status && status.status !== "Current"}
                  >{checking ? "Checking…" : (status?.status ?? "Checking…")}</span>
              </div>
              {#if source.summary}<p>{source.summary}</p>{/if}
              {#if evidence.excerpts[i]}<pre>{evidence.excerpts[i]}</pre>{/if}
              <div class="tools">
                <small
                  >{source.canonicalPath ?? ""}{source.byteStart !== null && source.byteEnd !== null
                    ? " · bytes " + source.byteStart + "–" + source.byteEnd
                    : ""}</small>
                {#if status?.text !== undefined}<button type="button" onclick={() => void show(i)}>View source</button
                  >{/if}
              </div>
            </li>
          {/each}
        </ol>
      {/if}
    {:else}
      <p>No project excerpts were added to the request.</p>
    {/if}
  </details>
</section>

<style>
section {
  min-width: 0;
  color: var(--ink-soft);
  font: 12px/1.5 var(--font-body, sans-serif);
  overflow-wrap: anywhere;
}
summary {
  cursor: pointer;
  font-weight: 600;
  padding: 5px 0;
}
p {
  margin: 4px 0;
}
.tools {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 6px;
}
button {
  cursor: pointer;
  color: var(--accent-dark);
  background: var(--surface);
  border: 1px solid var(--line);
  border-radius: 6px;
  font: inherit;
  padding: 4px 8px;
}
ol {
  padding: 0 0 0 20px;
  margin: 6px 0;
  max-height: 260px;
  overflow: auto;
}
li {
  padding: 8px 4px;
  border-top: 1px solid var(--line);
}
pre[tabindex] {
  position: relative;
  max-height: 240px;
}
mark {
  color: var(--ink);
  background: var(--theme-warning-bg, #ffedba);
  text-decoration: underline;
}
pre {
  font: inherit;
  white-space: pre-wrap;
  max-height: 130px;
  overflow: auto;
  padding: 8px;
  background: var(--surface-muted);
  border-radius: 6px;
  margin: 6px 0;
}
.stale,
p[role="status"] {
  font-weight: 600;
  color: var(--theme-warning-text, var(--ink));
}
</style>
