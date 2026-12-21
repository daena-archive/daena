<script lang="ts">
import { onMount } from "svelte";
import type { CheckpointChoice, CheckpointReview } from "./project/client";

let {
  review,
  choose,
}: {
  review: CheckpointReview;
  choose: (choice: CheckpointChoice | null) => void;
} = $props();
let dialog: HTMLDialogElement;
let selection = $state<CheckpointChoice | null>(null);
onMount(() => {
  dialog.showModal();
  return () => dialog.close();
});
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="review-heading"
  oncancel={(event) => {
    event.preventDefault();
    choose(null);
  }}>
  <h2 id="review-heading">Review portable files</h2>
  <p>
    Local includes your saved drafts. Portable shows the files on disk. Choose one version for the whole project. Daena
    will save both copies under <code>.daena/conflicts/</code> before replacing anything.
  </p>
  {#if review.differences.length}
    <section aria-label="Changed files">
      {#each review.differences as difference (difference.path)}
        <details open={review.differences.length === 1}>
          <summary>{difference.path}</summary>
          <div class="versions">
            <div>
              <strong>Local</strong>
              <pre>{difference.local ?? "File absent"}</pre>
            </div>
            <div>
              <strong>Portable</strong>
              <pre>{difference.external ?? "File absent"}</pre>
            </div>
          </div>
        </details>
      {/each}
    </section>
  {:else}
    <p>The file contents match. Keep local to refresh the checkpoint inventory.</p>
  {/if}
  {#if review.localError}<p role="alert">Local version unavailable. {review.localError}</p>{/if}
  {#if review.externalError}<p role="alert">Portable version unavailable. {review.externalError}</p>{/if}
  {#if selection}
    <p role="status">
      {selection === "local"
        ? "Replace the portable files with the local version?"
        : "Replace the local project with the portable files? Missing entries will be removed from the active project."}
    </p>
  {/if}
  <footer>
    <button type="button" class="review-action quiet-button" onclick={() => choose(null)}>Cancel</button>
    {#if selection}
      <button type="button" class="review-action quiet-button" onclick={() => (selection = null)}>Back</button>
      <button type="button" class="review-action primary-button" onclick={() => choose(selection)}
        >Save both and apply</button>
    {:else}
      {#if review.differences.length}
        <button
          type="button"
          class="review-action quiet-button"
          disabled={!!review.externalError}
          onclick={() => (selection = "external")}>Use portable files</button>
      {/if}
      <button
        type="button"
        class="review-action primary-button"
        disabled={!!review.localError}
        onclick={() => (selection = "local")}>Keep local</button>
    {/if}
  </footer>
</dialog>

<style>
dialog {
  width: min(900px, 90vw);
  max-height: 88vh;
  padding: 24px;
  border-radius: 14px;
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink);
  overflow-wrap: anywhere;
}
dialog::backdrop {
  background: rgb(0 0 0 / 45%);
}
h2 {
  margin: 0;
  font-size: 20px;
}
p {
  line-height: 1.5;
}
section {
  max-height: 42vh;
  overflow: auto;
}
details {
  border-top: 1px solid var(--line);
  padding: 10px 0;
}
summary {
  cursor: pointer;
}
.versions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 14px;
  margin-top: 12px;
}
pre {
  white-space: pre-wrap;
  background: var(--surface-muted);
  padding: 12px;
  font-size: 13px;
}
footer {
  display: flex;
  gap: 10px;
  flex-wrap: wrap;
  justify-content: flex-end;
  margin-top: 20px;
}
</style>
