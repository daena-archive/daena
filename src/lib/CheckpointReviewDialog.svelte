<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { onMount } from "svelte";
import type { CheckpointChoice, CheckpointReview } from "./project/client";

let {
  review,
  choose,
}: {
  review: CheckpointReview;
  choose: (choice: CheckpointChoice | null) => void;
} = $props();
const matching = $derived(!review.differences.length && !review.localError && !review.externalError);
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
  <h2 id="review-heading">{matching ? $ui("Files match") : $ui("Review portable files")}</h2>
  {#if matching}
    <p>
      {$ui(
        "The portable files match your saved work. Daena will back up both copies in {0}, write the local version to disk and update the file inventory.",
        ".daena/conflicts/",
      )}
    </p>
  {:else}
    <p>
      {$ui(
        "Local includes your saved drafts. Portable shows the files on disk. Choose one version for the whole project. Daena will save both copies under {0} before replacing anything.",
        ".daena/conflicts/",
      )}
    </p>
    {#if review.differences.length}
      <section aria-label={$ui("Changed files")}>
        {#each review.differences as difference (difference.path)}
          <details open={review.differences.length === 1}>
            <summary>{difference.path}</summary>
            <div class="versions">
              <div>
                <strong>{$ui("Local")}</strong>
                <pre>{difference.local ?? $ui("File absent")}</pre>
              </div>
              <div>
                <strong>{$ui("Portable")}</strong>
                <pre>{difference.external ?? $ui("File absent")}</pre>
              </div>
            </div>
          </details>
        {/each}
      </section>
    {/if}
  {/if}
  {#if review.localError}<p role="alert">{$ui("Local version unavailable. {0}", review.localError)}</p>{/if}
  {#if review.externalError}<p role="alert">{$ui("Portable version unavailable. {0}", review.externalError)}</p>{/if}
  {#if selection}
    <p role="status">
      {selection === "local"
        ? $ui("Replace the portable files with the local version?")
        : $ui(
            "Replace the local project with the portable files? Missing entries will be removed from the active project.",
          )}
    </p>
  {/if}
  <footer>
    <button type="button" class="quiet-button" onclick={() => choose(null)}>{$ui("Cancel")}</button>
    {#if matching}
      <button type="button" class="primary-button" onclick={() => choose("local")}
        >{$ui("Back up and refresh files")}</button>
    {:else if selection}
      <button type="button" class="quiet-button" onclick={() => (selection = null)}>{$ui("Back")}</button>
      <button type="button" class="primary-button" onclick={() => choose(selection)}
        >{$ui("Save both and apply")}</button>
    {:else}
      {#if review.differences.length}
        <button
          type="button"
          class="quiet-button"
          disabled={!!review.externalError}
          onclick={() => (selection = "external")}>{$ui("Use portable files")}</button>
      {/if}
      <button type="button" class="primary-button" disabled={!!review.localError} onclick={() => (selection = "local")}
        >{$ui("Keep local")}</button>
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
