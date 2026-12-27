<script lang="ts">
import type { Snippet } from "svelte";

let {
  title,
  message = "",
  workspace = false,
  showMark = true,
  actions,
}: {
  title: string;
  message?: string;
  workspace?: boolean;
  showMark?: boolean;
  actions?: Snippet;
} = $props();
</script>

{#if workspace}
  <section class="workspace-start" class:choices={!message}>
    <div>
      <h2>{title}</h2>
      {#if message}<p>{message}</p>{/if}
      {@render actions?.()}
    </div>
  </section>
{:else}
  <div class="entity-empty" role="status">
    {#if showMark}<span class="empty-mark" aria-hidden="true">✦</span>{/if}
    <strong>{title}</strong>
    <p>{message}</p>
    {@render actions?.()}
  </div>
{/if}

<style>
.entity-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 28px 18px;
  color: var(--ink-faint);
  text-align: center;
}
.empty-mark {
  display: grid;
  width: 38px;
  height: 38px;
  place-items: center;
  border-radius: 50%;
  background: var(--surface-muted);
  color: var(--accent-dark);
  font-size: 18px;
}
.entity-empty strong {
  color: var(--ink);
  font: 500 16px/1.3 var(--font-display);
}
.entity-empty p {
  max-width: 36ch;
  margin: 0;
  font-size: 11px;
  line-height: 1.5;
}
.workspace-start {
  padding: clamp(40px, 11cqi, 116px) 40px 48px;
  border-top: 1px solid var(--line);
  color: var(--ink);
  overflow-wrap: anywhere;
}
.workspace-start > div {
  max-width: 580px;
  margin-inline: auto;
}
.workspace-start.choices {
  padding-top: clamp(32px, 9cqi, 96px);
}
.choices > div {
  max-width: 610px;
}
.workspace-start h2 {
  margin: 0;
  font: var(--type-project);
  font-size: 2.125rem;
}
.workspace-start p {
  max-width: 500px;
  margin: 20px 0 28px;
  font: var(--type-article);
}
@container workbench (max-width: 760px) {
  .workspace-start {
    padding-inline: 20px;
  }
  .workspace-start h2 {
    font: var(--type-subject);
  }
}
</style>
