<script lang="ts">
import { ui } from "$lib/i18n/ui";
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
<section aria-label={$ui("Proposal sources")}>
  {#if evidence.lexicalFallback}<p>{$ui("Keyword search only. Semantic search was unavailable.")}</p>{/if}
  {#if stale}<p role="status">
      {$ui(
        stale === 1
          ? "{0} source has changed or disappeared. Review the original excerpts before accepting."
          : "{0} sources have changed or disappeared. Review the original excerpts before accepting.",
        stale,
      )}
    </p>{/if}
  <details
    ontoggle={(event) => {
      if (event.currentTarget.open && !checking) void refresh(evidence);
    }}>
    <summary
      >{$ui("Sources ({0})", evidence.sources.length)}{evidence.hybrid ? $ui(" · Hybrid search") : ""}{evidence.omitted
        ? $ui(evidence.omitted === 1 ? " · {0} passage omitted" : " · {0} passages omitted", evidence.omitted)
        : ""}</summary>
    {#if evidence.omittedSources}<p>
        {$ui(
          evidence.omittedSources === 1 ? "{0} source was left out entirely." : "{0} sources were left out entirely.",
          evidence.omittedSources,
        )}
      </p>{/if}
    {#if evidence.sources.length}
      <div class="tools">
        <span>{$ui("Excerpts sent with this request")}</span>
        <button type="button" disabled={checking} onclick={() => void refresh(evidence)}
          >{checking ? $ui("Checking…") : $ui("Check again")}</button>
      </div>
      {#if selected !== null && statuses[selected]}
        {@const index = selected}
        {@const source = evidence.sources[index]}
        {@const status = statuses[index]}
        {@const fragment = sourceLocation(source, status, evidence.excerpts[index])}
        <div class="tools">
          <button type="button" onclick={() => (selected = null)}>{$ui("Back to excerpts")}</button>
          <button type="button" disabled={index === 0} onclick={() => void show(index - 1)}>{$ui("Previous")}</button>
          <button type="button" disabled={index + 1 === evidence.sources.length} onclick={() => void show(index + 1)}
            >{$ui("Next")}</button>
        </div>
        <strong
          >{index + 1} / {evidence.sources.length} · {status.name} · {checking
            ? $ui("Checking…")
            : $ui(status.status)}{fragment.line ? $ui(" · Line {0}", fragment.line) : ""}</strong>
        <p>{source.canonicalPath}</p>
        {#if status.status === "Changed"}<p>
            {$ui("Current version shown below. The cited excerpt belongs to an older revision.")}
          </p>{/if}
        <pre
          bind:this={viewer}
          tabindex="-1"
          aria-label={$ui("Source text")}>{fragment.before}{#if fragment.highlight}<mark>{fragment.highlight}</mark
            >{/if}{fragment.after}</pre>
        {#if status.status !== "Current"}<p>{$ui("Original excerpt")}</p>
          <pre>{evidence.excerpts[index]}</pre>{/if}
      {:else}
        <ol>
          {#each evidence.sources as source, i}
            {@const status = statuses[i]}
            <li>
              <div class="tools">
                <strong>{status?.name || source.canonicalPath || $ui("Source")} · {source.sourceKind}</strong>
                <span class:stale={status && status.status !== "Current"}
                  >{!checking && status ? $ui(status.status) : $ui("Checking…")}</span>
              </div>
              {#if source.summary}<p>{source.summary}</p>{/if}
              {#if evidence.excerpts[i]}<pre>{evidence.excerpts[i]}</pre>{/if}
              <div class="tools">
                <small
                  >{source.canonicalPath ?? ""}{source.byteStart !== null && source.byteEnd !== null
                    ? $ui(" · bytes {0}–{1}", source.byteStart, source.byteEnd)
                    : ""}</small>
                {#if status?.text !== undefined}<button type="button" onclick={() => void show(i)}
                    >{$ui("View source")}</button
                  >{/if}
              </div>
            </li>
          {/each}
        </ol>
      {/if}
    {:else}
      <p>{$ui("No project excerpts were added to the request.")}</p>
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
