<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import type { Snippet } from "svelte";

interface Props {
  visible: boolean;
  loading: boolean;
  loadError: string;
  validationError: string;
  saving: boolean;
  saveError: string;
  dirty: boolean;
  savedAt: string;
  actions?: Snippet;
  onRetryLoad: () => void;
  onRetrySave: () => void;
}

let {
  visible, loading, loadError, validationError, saving, saveError, dirty, savedAt, actions, onRetryLoad, onRetrySave,
}: Props = $props();
</script>

{#if visible}
  <div class="editor-status" role="status" aria-live="polite">
    {#if loading}
      <span class="status-dot status-saving"></span> {$ui("Loading…")} {:else if loadError}
      <span class="status-dot status-warning"></span><span title={$nativeErrorText(loadError)}>{$ui("Could not load entry")}</span>
      <button class="quiet-button" type="button" onclick={onRetryLoad}>{$ui("Retry")}</button>
    {:else if validationError}
      <span class="status-dot status-warning"></span><span title={$ui(validationError)}>{$ui("Correct dates to save")}</span>
    {:else if saving}
      <span class="status-dot status-saving"></span> {$ui("Saving…")} {:else if saveError}
      <span class="status-dot status-warning"></span><span title={$nativeErrorText(saveError)}>{$ui("Save paused — retrying")}</span>
      <button class="quiet-button" type="button" onclick={onRetrySave}>{$ui("Retry now")}</button>
    {:else if dirty}
      <span class="status-dot status-warning"></span> {$ui("Unsaved changes")} {:else if savedAt}
      <span class="status-saved">✓</span> {$ui("Saved {0}", savedAt)} {/if}
    {#if actions}{@render actions()}{/if}
  </div>
{/if}

<style>
.editor-status {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  align-items: center;
  gap: 4px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.status-dot {
  display: inline-block;
  width: 7px;
  height: 7px;
  margin-right: 1px;
  border-radius: 50%;
}
.status-saving,
.status-warning {
  background: #d6a35f;
}
.status-saved {
  margin-right: 1px;
  color: var(--theme-success-text, #6fa276);
}
</style>
