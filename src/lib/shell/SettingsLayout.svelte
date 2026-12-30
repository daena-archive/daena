<script lang="ts">
import { ChevronLeft } from "@lucide/svelte";
import type { Snippet } from "svelte";
import { ui } from "$lib/i18n/ui";

let {
  kind,
  title,
  scope,
  sections,
  navigation,
  children,
  onBack,
}: {
  kind: "settings" | "project";
  title: string;
  scope: string;
  sections: string;
  navigation: Snippet;
  children: Snippet;
  onBack: () => void;
} = $props();
</script>

<section class={kind === "settings" ? "settings-view" : "project-center"} aria-label={title}>
  <header>
    <div>
      <h1>{title}</h1>
      <p>{scope}</p>
    </div>
    <button type="button" class="quiet-button" onclick={onBack}>
      <ChevronLeft size={14} aria-hidden="true" />
      {$ui("Back")}
    </button>
  </header>
  <div class="{kind}-layout">
    <nav class="{kind}-nav" aria-label={sections}>{@render navigation()}</nav>
    <div class="{kind}-panel">{@render children()}</div>
  </div>
</section>

<style>
section {
  min-height: calc(100vh - var(--shell-topbar-height, 44px));
  padding: 18px 16px 40px;
  color: var(--ink);
  background: var(--canvas);
  --inset: clamp(12px, 3cqw, 30px);
}
header,
header div {
  display: flex;
  align-items: center;
  gap: 8px 20px;
  flex-wrap: wrap;
  overflow-wrap: anywhere;
}
header {
  justify-content: space-between;
  padding: 18px var(--inset);
  border-bottom: 1px solid var(--line-strong);
}
header div {
  flex: 1 1 220px;
}
h1 {
  margin: 0;
  font: var(--type-subject);
}
p {
  margin: 0;
  color: var(--secondary-ink);
  font: var(--type-control);
}
section > div {
  display: grid;
  grid-template-columns: 174px minmax(0, 1fr);
  gap: 32px;
  align-items: start;
  padding: 40px var(--inset) 0;
}
nav {
  position: sticky;
  top: 16px;
  display: grid;
  gap: 5px;
}
nav :global(button) {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: max(38px, var(--control-min-height));
  padding: 8px 12px;
  background: transparent;
  color: var(--secondary-ink);
  border: 0;
  border-radius: var(--control-radius);
  text-align: start;
  overflow-wrap: anywhere;
  font: var(--type-control);
  font-weight: 600;
  cursor: pointer;
}
nav :global(button:hover) {
  background: var(--selection-bg);
  color: var(--ink);
}
nav :global(button[aria-current="page"]) {
  background: var(--action-bg);
  color: var(--action-ink);
}
section > div > div {
  min-width: 0;
}
@container workbench (max-width: 760px) {
  section {
    padding: 8px 12px 28px;
    --inset: 0px;
  }
  header {
    padding-block: 12px;
  }
  section > div {
    grid-template-columns: minmax(0, 1fr);
    gap: 22px;
    padding-top: 18px;
  }
  nav {
    position: static;
    grid-template-columns: repeat(auto-fit, minmax(min(160px, 100%), 1fr));
  }
}
@media (max-height: 600px) {
  nav {
    position: static;
  }
  @container workbench (max-width: 760px) {
    nav {
      display: flex;
      overflow-x: auto;
      padding: 5px;
    }
    nav :global(button) {
      flex: none;
    }
  }
}
</style>
