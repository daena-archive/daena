<script lang="ts">
import { project, type Entity, type GitConflictReview } from "$lib/project/client";
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import { friendly, snapshotChangeLabel } from "./snapshot-helpers";

let {
  paths,
  entities,
  disabled,
  resolve,
}: {
  paths: string[];
  entities: Entity[];
  disabled: boolean;
  resolve: (path: string, token: string, choice: Choice) => void;
} = $props();

type Choice = "current" | "incoming" | "working";
let path = $state("");
let review = $state<GitConflictReview | null>(null);
let error = $state("");
let request = 0;

async function compare(next: string) {
  const id = ++request;
  path = next === path ? "" : next;
  review = null;
  error = "";
  if (!path) return;
  try {
    const result = await project.gitReviewConflict(path);
    if (id === request) review = result;
  } catch (cause) {
    if (id === request) error = friendly(cause);
  }
}
</script>

<p>
  {$ui(
    "Compare each file before staging a resolution. For a combination of both versions, edit the file on disk, remove the conflict markers and refresh. Resolve unsupported files in Git.",
  )}
</p>
{#each paths as item}
  {@const name = item.startsWith("entities/") && entities.find((entity) => entity.id === item.split("/")[1])?.name}
  <div class="file">
    <div class="row">
      <div>
        <strong>{name ? name + " · " : ""}{snapshotChangeLabel(item)}</strong>
        {#if item.startsWith("entities/")}<small>{item}</small>{/if}
      </div>
      <button
        type="button"
        class="quiet-button"
        {disabled}
        aria-expanded={path === item}
        onclick={() => void compare(item)}>
        {path === item ? $ui("Close") : $ui("Compare")}
      </button>
    </div>
    {#if path === item}
      {#if error}
        <p role="alert">{$nativeErrorText(error)}</p>
      {:else if review}
        {@const token = review.token}
        <div class="versions">
          <div>
            <strong>{$ui("Current branch")}</strong>
            <pre dir="auto">{review.current}</pre>
            <button type="button" class="quiet-button" {disabled} onclick={() => resolve(item, token, "current")}
              >{$ui("Use current…")}</button>
          </div>
          <div>
            <strong>{$ui("Incoming branch")}</strong>
            <pre dir="auto">{review.incoming}</pre>
            <button type="button" class="quiet-button" {disabled} onclick={() => resolve(item, token, "incoming")}
              >{$ui("Use incoming…")}</button>
          </div>
        </div>
        <details>
          <summary>{$ui("Working file on disk")}</summary>
          <pre dir="auto">{review.working}</pre>
          <button type="button" class="quiet-button" {disabled} onclick={() => resolve(item, token, "working")}
            >{$ui("Use working file…")}</button>
        </details>
      {:else}
        <p role="status">{$ui("Loading versions…")}</p>
      {/if}
    {/if}
  </div>
{/each}

<style>
.file {
  display: grid;
  gap: 12px;
  min-width: 0;
  padding-top: 12px;
  border-top: 1px solid var(--line);
  overflow-wrap: anywhere;
  font-size: 13px;
}
.row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.row > div {
  flex: 1 1 12rem;
  min-width: 0;
}
small,
p {
  display: block;
  margin: 4px 0;
  color: var(--ink-soft);
  line-height: 1.5;
}
.versions {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(230px, 100%), 1fr));
  gap: 12px;
}
pre {
  max-height: 30vh;
  overflow: auto;
  white-space: pre-wrap;
  padding: 10px;
  border-radius: 6px;
  background: var(--surface);
  border: 1px solid var(--line);
  font-size: 12px;
  line-height: 1.5;
}
summary {
  cursor: pointer;
}
</style>
