<script lang="ts">
import type { Snippet } from "svelte";

let {
  title,
  description,
  nav,
  layout,
  actions,
  onGuide,
  guideLabel = "Show guide",
}: {
  title: string;
  description: string;
  nav?: Snippet;
  layout?: Snippet;
  actions?: Snippet;
  onGuide?: () => void;
  guideLabel?: string;
} = $props();

const descriptionId = $props.id();
</script>

<header class="workspace-heading" aria-describedby={description ? descriptionId : undefined}>
  <div class="heading-title">
    <h1 title={description || undefined}>{title}</h1>
    {#if description}<p id={descriptionId} class="visually-hidden">{description}</p>{/if}
  </div>
  {#if nav}
    <div class="heading-nav">{@render nav()}</div>
  {/if}
  <div class="heading-spacer"></div>
  {#if layout || onGuide || actions}
    <div class="heading-actions">
      {#if layout}{@render layout()}{/if}
      {#if onGuide}
        <button type="button" class="workspace-guide-button" aria-label={guideLabel} onclick={onGuide}>?</button>
      {/if}
      {#if actions}{@render actions()}{/if}
    </div>
  {/if}
</header>

<style>
.workspace-heading {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 16px;
  min-height: 58px;
  box-sizing: border-box;
  padding: 8px 40px;
}
.heading-title {
  display: flex;
  min-width: 0;
  flex: 0 1 auto;
  flex-direction: column;
}
.heading-nav {
  display: flex;
  min-width: 0;
  flex: 0 1 auto;
  align-items: center;
}
.heading-spacer {
  flex: 1 1 auto;
}
.workspace-heading h1 {
  margin: 3px 0 0;
  overflow: hidden;
  color: var(--ink);
  font: 500 24px/1.15 var(--font-display);
  text-overflow: ellipsis;
  white-space: nowrap;
}
.heading-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}
.workspace-guide-button {
  display: flex;
  align-items: center;
  justify-content: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  padding: 0;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  background: transparent;
  color: var(--secondary-ink);
  font-size: 14px;
  font-weight: 700;
  cursor: pointer;
}
.workspace-guide-button:hover {
  border-color: var(--accent);
  background: var(--surface-muted);
  color: var(--ink);
}
.heading-actions :global(.primary-button svg) {
  flex: none;
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}

@container workbench (max-width: 1040px) {
  .workspace-heading {
    padding-inline: 28px;
  }
}

@container workbench (max-width: 760px) {
  .workspace-heading {
    padding: 8px 17px;
    gap: 7px 10px;
  }
  .workspace-heading h1 {
    font-size: 19px;
    margin: 0;
  }
}
</style>
