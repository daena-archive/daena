<script lang="ts">
import { messages } from "$lib/i18n";
import { ui } from "$lib/i18n/ui";
import { X } from "@lucide/svelte";
import type { Snippet } from "svelte";
import WorkbenchState from "./WorkbenchState.svelte";

interface Props {
  loading?: boolean;
  error?: string;
  empty?: boolean;
  children?: Snippet;
  element?: HTMLElement | null;
  onScroll?: () => void;
  onRetry?: () => void;
  onDismiss?: () => void;
}

let {
  loading = false,
  error = "",
  empty = false,
  children,
  element = $bindable(null),
  onScroll = () => {},
  onRetry = () => {},
  onDismiss,
}: Props = $props();
</script>

<aside
  bind:this={element}
  class:inspector-empty={empty}
  class="inspector-panel panel-surface"
  data-guide="workspace-inspector"
  aria-label={$messages.inspector.title}
  aria-busy={loading}
  tabindex="-1"
  onscroll={onScroll}>
  {#if onDismiss}
    <button
      class="dismiss"
      type="button"
      aria-label={$ui("Hide details")}
      title={$ui("Hide details")}
      onclick={onDismiss}><X size={18} strokeWidth={1.8} aria-hidden="true" /></button>
  {/if}
  {#if loading}
    <WorkbenchState kind="loading" compact title={$messages.inspector.loading} message={$messages.inspector.reading} />
  {:else if error}
    {#snippet retryAction()}<button type="button" onclick={onRetry}>{$messages.inspector.retry}</button>{/snippet}
    <WorkbenchState
      kind="error"
      compact
      title={$messages.inspector.unavailable}
      message={error}
      actions={retryAction} />
  {:else if empty}
    <WorkbenchState
      kind="empty"
      compact
      title={$messages.inspector.noneSelected}
      message={$messages.inspector.selectEntry} />
  {:else if children}
    {@render children()}
  {/if}
</aside>

<style>
.inspector-panel {
  position: relative;
  min-width: 0;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--line);
  border-radius: var(--pane-radius, 12px);
  background: var(--surface);
  box-shadow: var(--pane-shadow, var(--shadow-sm));
}
.inspector-panel:focus-visible {
  outline-offset: -3px;
}
.dismiss {
  position: absolute;
  inset-block-start: 12px;
  inset-inline-end: 12px;
  display: grid;
  place-items: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: var(--surface);
  color: var(--ink);
  cursor: pointer;
}
.dismiss:hover {
  background: var(--selection-bg);
}
.dismiss ~ :global(.inspector-heading),
.dismiss ~ :global(.workbench-state) {
  padding-inline-end: calc(var(--control-min-height) + 24px);
}
.inspector-panel :global(.workbench-state button) {
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: 7px;
  background: var(--surface);
  color: var(--ink-soft);
  cursor: pointer;
  font: 700 10px var(--font-body);
}
@container workbench (max-width: 1180px) {
  .inspector-panel {
    min-height: auto;
  }
}
@container workbench (max-width: 760px) {
  .inspector-panel {
    width: 100%;
    min-height: auto;
    border-radius: var(--pane-radius, 11px);
  }
}
</style>
