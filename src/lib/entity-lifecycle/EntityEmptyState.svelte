<script lang="ts">
import type { Snippet } from "svelte";

let {
  title,
  message = "",
  workspace = false,
  choices = false,
  actions,
}: {
  title: string;
  message?: string;
  workspace?: boolean;
  choices?: boolean;
  actions?: Snippet;
} = $props();
</script>

{#if workspace}
  <section class="workspace-start" class:choices>
    <div>
      <h2>{title}</h2>
      {#if message}<p>{message}</p>{/if}
      <div class="start-actions">{@render actions?.()}</div>
    </div>
  </section>
{:else}
  <div class="entity-empty" role="status">
    <strong>{title}</strong>
    {#if message}<p>{message}</p>{/if}
    {@render actions?.()}
  </div>
{/if}

<style>
.entity-empty {
  display: grid;
  justify-items: center;
  gap: 12px;
  padding: 36px 16px;
  color: var(--secondary-ink);
  text-align: center;
  overflow-wrap: anywhere;
}
.entity-empty strong {
  color: var(--ink);
  font: 500 16px/1.3 var(--font-display);
}
.entity-empty p {
  max-width: 36ch;
  margin: 0;
  font: var(--type-row);
  font-weight: 400;
}
.workspace-start {
  padding: clamp(40px, 9cqi, 96px) 40px 48px;
  border-top: 1px solid var(--line);
  color: var(--ink);
  overflow-wrap: anywhere;
}
.workspace-start > div {
  max-width: 580px;
  margin-inline: auto;
}
.workspace-start h2 {
  margin: 0;
  font: var(--type-subject);
}
.workspace-start p {
  max-width: 500px;
  margin: 16px 0 0;
  font: var(--type-article);
}
.start-actions {
  margin-top: 24px;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
.start-actions :global(button) {
  max-width: 100%;
}
.start-actions :global(svg) {
  flex: none;
}
.choices .start-actions {
  display: block;
  margin-top: 32px;
}
@container workbench (max-width: 760px) {
  .workspace-start {
    padding-inline: 20px;
  }
}
</style>
