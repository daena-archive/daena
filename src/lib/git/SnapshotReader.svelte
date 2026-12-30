<script lang="ts">
import SnapshotMap from "./SnapshotMap.svelte";
import SnapshotCanvas from "./SnapshotCanvas.svelte";
import type { ReadMapAsset } from "./snapshot-map";
import { onMount, tick } from "svelte";
import { ArrowLeft, BookOpen, LockKeyhole, Search } from "@lucide/svelte";
import { project, type GitLogEntry, type GitSnapshot } from "$lib/project/client";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { friendly, snapshotDateLabel } from "./snapshot-helpers";

let {
  entry,
  projectId,
  close,
  unavailable,
}: {
  entry: GitLogEntry;
  projectId: string;
  close: () => void;
  unavailable: () => void;
} = $props();

let dialog: HTMLDialogElement;
let content = $state<HTMLElement>();
let result = $state.raw<GitSnapshot | null>(null);
let error = $state("");
let query = $state("");
let selected = $state("");
let parentCanvas = $state("");
const data = $derived(result?.snapshot);
const entries = $derived([...(data?.entities ?? [])].sort((a, b) => a.name.localeCompare(b.name)));
const byId = $derived(new Map(entries.map((item) => [item.id, item])));
const documents = $derived(new Map(data?.documents.map((doc) => [doc.entity_id, doc.body])));
const current = $derived(byId.get(selected));
const isMap = $derived(current?.entity_type === "daena.maps:world-map");
const isCanvas = $derived(current?.entity_type === "daena.maps:canvas");
const term = $derived(query.trim().toLocaleLowerCase());
const matches = $derived(
  entries.filter(
    (item) =>
      !term ||
      item.name.toLocaleLowerCase().includes(term) ||
      documents.get(item.id)?.toLocaleLowerCase().includes(term),
  ),
);
const records = $derived(data?.module_records.filter((record) => (record.owner_entity_id ?? "") === selected) ?? []);
const fields = $derived(data?.fields.filter((field) => field.entity_id === selected) ?? []);
const links = $derived(
  data?.relationships.filter((link) => link.source_id === selected || link.target_id === selected) ?? [],
);
const files = $derived(
  data?.assets.filter((asset) => (selected ? asset.entity_id === selected : asset.reference_scope === "project")) ?? [],
);

function documentParts(body: string) {
  const parts: { label: string; id?: string }[] = [];
  let start = 0;
  // Only historical entity references are interactive. Never interpret
  // HTML, external URLs or images embedded in historical Markdown.
  for (const match of body.matchAll(/\[\[([^\]\n]*)\]\]\(([^)\n]+)\)|\[([^\]\n]*)\]\(daena:\/\/entity\/([^)\n]+)\)/g)) {
    const id = match[2] ?? match[4];
    const target = byId.get(id);
    if (!target) continue;
    parts.push({ label: body.slice(start, match.index) }, { label: match[1] || match[3] || target.name, id });
    start = match.index + match[0].length;
  }
  parts.push({ label: body.slice(start) });
  return parts;
}

const readMapAsset: ReadMapAsset = async (mapId, assetId, signal) => {
  signal.throwIfAborted();
  const requestId = crypto.randomUUID();
  const cancel = () => void project.gitCancelSnapshot(requestId).catch(() => {});
  signal.addEventListener("abort", cancel);
  try {
    return await project.gitSnapshotMapAsset(entry.hash, projectId, requestId, mapId, assetId);
  } finally {
    signal.removeEventListener("abort", cancel);
  }
};

async function navigate(id: string, fromCanvas = "") {
  parentCanvas = fromCanvas;
  selected = id;
  await tick();
  if (!content) return;
  content.scrollTop = 0;
  content.focus({ preventScroll: true });
}

onMount(() => {
  const requestId = crypto.randomUUID();
  let active = true;
  dialog.showModal();
  void project
    .gitOpenSnapshot(entry.hash, projectId, requestId)
    .then((value) => {
      if (active) result = value;
    })
    .catch((cause) => {
      if (!active) return;
      error = friendly(cause);
      unavailable();
    });
  return () => {
    active = false;
    if (!result && !error) void project.gitCancelSnapshot(requestId).catch(() => {});
    dialog.close();
  };
});
</script>

<dialog
  class="snapshot-reader"
  bind:this={dialog}
  aria-labelledby="reader-title"
  oncancel={(event) => {
    event.preventDefault();
    close();
  }}>
  <header>
    <div>
      <span class="eyebrow"><LockKeyhole size={13} /> {$ui("Read-only snapshot")}</span>
      <h2 id="reader-title">{entry.subject || $ui("Untitled snapshot")}</h2>
      <small>{snapshotDateLabel(entry.date)} · {entry.author}</small>
    </div>
    <button class="quiet-button" onclick={close}><ArrowLeft size={15} />{$ui("Return to live project")}</button>
  </header>
  {#if error}
    <div role="alert" class="notice">
      <h3>{$ui("This snapshot could not open as a project")}</h3>
      <p>{$nativeErrorText(error)}</p>
      <p>
        {$ui(
          "Your live project is unchanged. Return to history and use Review changes to inspect the individual files.",
        )}
      </p>
    </div>
  {:else if result && data}
    <div class="layout">
      <aside>
        <label
          ><Search size={15} /><input
            type="search"
            placeholder={$ui("Search this snapshot")}
            aria-label={$ui("Search this snapshot")}
            bind:value={query} /></label>
        <nav aria-label={$ui("Snapshot entries")}>
          <button aria-current={!selected} onclick={() => void navigate("")}
            ><BookOpen size={15} />{result.name}</button>
          {#each matches as item (item.id)}
            <button aria-current={selected === item.id} onclick={() => void navigate(item.id)}>
              {item.deleted ? $ui("{0} (archived)", item.name) : item.name}
            </button>
          {:else}
            <p>{term ? $ui("No matching entries") : $ui("No entries")}</p>
          {/each}
        </nav>
      </aside>
      <article bind:this={content} tabindex="-1">
        {#if current}
          <span class="eyebrow"
            >{isMap
              ? $ui(current.deleted ? "Map · Archived" : "Map")
              : isCanvas
                ? $ui(current.deleted ? "Map canvas · Archived" : "Map canvas")
                : current.deleted
                  ? $ui("{0} · Archived", current.entity_type ?? $ui("Entry"))
                  : (current.entity_type ?? $ui("Entry"))}</span>
          <h2>{current.name}</h2>
          {#if parentCanvas}
            <button class="quiet-button back" onclick={() => void navigate(parentCanvas)}
              ><ArrowLeft size={14} />{$ui("Back to {0}", byId.get(parentCanvas)?.name)}</button>
          {/if}
          {#if isMap || isCanvas}
            {#key selected}
              {#if isMap}
                <SnapshotMap {result} id={selected} read={readMapAsset} />
              {:else}
                <SnapshotCanvas
                  {result}
                  read={readMapAsset}
                  layout={fields.find((f) => f.namespace === "maps" && f.key === "canvasLayout")?.value}
                  open={(id) => void navigate(id, selected)} />
              {/if}
            {/key}
          {/if}
          {#if documents.has(selected)}
            <div class="prose" dir="auto">
              {#each documentParts(documents.get(selected) ?? "") as part}{#if part.id}<button
                    class="link"
                    onclick={() => void navigate(part.id!)}>{part.label}</button
                  >{:else}{part.label}{/if}{/each}
            </div>
          {/if}
          {#snippet fieldList(items: typeof fields)}
            <dl>
              {#each items as field}
                <dt>{field.namespace} · {field.key}</dt>
                <dd>{typeof field.value === "string" ? field.value : JSON.stringify(field.value, null, 2)}</dd>
              {/each}
            </dl>
          {/snippet}
          {@const stored = fields.filter((f) => (isMap || isCanvas) && f.namespace === "maps")}
          {@const other = fields.filter((f) => !stored.includes(f))}
          {#if other.length}
            <h3>{$ui("Fields")}</h3>
            {@render fieldList(other)}
          {/if}
          {#if stored.length}
            {#key selected}
              <details class="stored"><summary>{$ui("View stored data")}</summary>{@render fieldList(stored)}</details>
            {/key}
          {/if}
          {#if links.length}
            <h3>{$ui("Relationships")}</h3>
            {#each links as relationship}
              {@const outgoing = relationship.source_id === selected}
              {@const id = outgoing ? relationship.target_id : relationship.source_id}
              <p>
                {relationship.relationship_type}
                {outgoing ? "→" : "←"}
                {#if byId.has(id)}
                  <button class="link" onclick={() => void navigate(id)}>{byId.get(id)?.name}</button>
                {:else}{$ui("Missing entry")}{/if}
              </p>
            {/each}
          {/if}
        {:else}
          <span class="eyebrow">{$ui("Project overview")}</span>
          <h2>{result.name}</h2>
          <div class="counts">
            <div><strong>{entries.length}</strong> {$ui("Entries")}</div>
            <div><strong>{documents.size}</strong> {$ui("Documents")}</div>
            <div><strong>{data.assets.length}</strong> {$ui("Attachments")}</div>
          </div>
          <p>
            {$ui(
              "Choose an entry or search its name and writing. This view includes unchanged entries as they were saved in this snapshot.",
            )}
          </p>
        {/if}
        {#if files.length}
          <h3>{$ui("Attachments")}</h3>
          {#each files as file}
            <figure>
              <figcaption>
                {$ui(file.size === 1 ? "{0} · {1} byte" : "{0} · {1} bytes", file.filename, file.size.toLocaleString())}
              </figcaption>
              {#if result.images[file.path]}
                <img src={result.images[file.path]} alt={file.filename} loading="lazy" />
              {/if}
              <details>
                <summary>{$ui("Stored file details")}</summary><code>{file.path}<br />{file.content_hash}</code>
              </details>
            </figure>
          {/each}
        {/if}
        {#if records.length}
          <h3>{$ui("Module records")}</h3>
          {#each records as record}
            <details>
              <summary>{record.module_id} · {record.collection} · {record.id}</summary>
              <pre>{JSON.stringify(record.value, null, 2)}</pre>
            </details>
          {/each}
        {/if}
      </article>
    </div>
  {:else}
    <p class="notice" role="status">{$ui("Reading and validating snapshot files…")}</p>
  {/if}
</dialog>

<style>
dialog {
  width: min(1080px, 94vw);
  height: min(820px, 90vh);
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  border-radius: 14px;
  padding: 0;
  overflow: hidden;
  overflow-wrap: anywhere;
}
dialog[open] {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
}
dialog::backdrop {
  background: rgb(0 0 0 / 46%);
}
header,
.eyebrow,
label,
nav button {
  display: flex;
  align-items: center;
  gap: 8px;
}
header {
  padding: 18px 24px;
  justify-content: space-between;
  border-bottom: 1px solid var(--line);
}
header > button {
  flex-shrink: 0;
}
dialog :global(.quiet-button) {
  overflow-wrap: anywhere;
}
.back {
  margin-bottom: 12px;
}
header h2 {
  margin: 4px 0;
  font-size: 18px;
  overflow: auto;
  max-height: 10vh;
}
.eyebrow {
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.08em;
  font-weight: 700;
  color: var(--accent-dark);
}
small,
dt,
details,
nav p,
.counts {
  color: var(--ink-soft);
  font-size: 12px;
}
.layout {
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(200px, 28%) minmax(0, 1fr);
}
aside {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  padding: 14px;
  background: var(--canvas);
  border-right: 1px solid var(--line);
  min-height: 0;
}
label {
  padding: 0 8px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
}
input {
  background: transparent;
  border: none;
  padding: 10px 0;
  min-width: 0;
  width: 100%;
  font: inherit;
  color: inherit;
  font-size: 13px;
}
nav,
article,
.notice {
  overflow: auto;
}
nav {
  margin-top: 10px;
}
nav button {
  width: 100%;
  padding: 9px;
  text-align: left;
  border: none;
  background: none;
  color: inherit;
  font-family: inherit;
  border-radius: 6px;
  font-size: 13px;
  cursor: pointer;
  overflow-wrap: anywhere;
}
nav button:hover {
  background: var(--surface);
}
nav button[aria-current="true"] {
  background: var(--surface-warm);
  color: var(--accent-dark);
  font-weight: 700;
}
article,
.notice {
  padding: clamp(18px, 4vw, 50px);
  line-height: 1.6;
  font-size: 14px;
}
article h2 {
  font: 600 28px/1.2 var(--font-display, Georgia, serif);
  margin: 8px 0 20px;
}
h3 {
  margin: 24px 0 8px;
  font-size: 14px;
  border-top: 1px solid var(--line);
  padding-top: 14px;
}
.prose,
pre,
dd {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.prose {
  font: 17px/1.75 var(--font-display, Georgia, serif);
  max-width: 72ch;
}
.link {
  color: var(--accent-dark);
  background: none;
  padding: 0;
  border: none;
  text-decoration: underline;
  font: inherit;
  cursor: pointer;
}
.counts {
  display: flex;
  flex-wrap: wrap;
  gap: 24px;
  padding: 16px 0;
  border-block: 1px solid var(--line);
}
.counts strong {
  display: block;
  font-size: 20px;
  color: var(--ink);
}
dd,
figure {
  margin: 0 0 16px;
}
img {
  max-width: 100%;
  max-height: 44vh;
  object-fit: contain;
}
summary {
  cursor: pointer;
}
.stored {
  margin-top: 16px;
}
@media (max-width: 680px) {
  header {
    padding: 12px;
    flex-wrap: wrap;
  }
  .layout {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(110px, 32%) minmax(0, 1fr);
  }
  aside {
    border-bottom: 1px solid var(--line);
    padding: 8px;
  }
}
</style>
