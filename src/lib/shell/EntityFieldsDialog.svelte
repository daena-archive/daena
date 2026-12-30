<script lang="ts">
import EntityHoverCard from "$lib/EntityHoverCard.svelte";
import type { Entity } from "$lib/project/client";
import type { OpenIntent } from "$lib/navigation/open-intent";
import { ui } from "$lib/i18n/ui";
import { messages } from "$lib/i18n";
import type { Snippet } from "svelte";
import { X } from "@lucide/svelte";
import { trapModalTab } from "./modalFocus";
import type { EntityFieldsTab, EntityFieldsTabId } from "./entityFields";

let {
  title,
  subtitle = null,
  tabs,
  activeTab = $bindable(),
  relationships,
  profile,
  assets,
  maps,
  backlinks,
  entities = [],
  isMac = false,
  onOpenEntity,
  beforeLeaveProfile,
  onClose,
}: {
  title: string;
  subtitle?: string | null;
  tabs: EntityFieldsTab[];
  activeTab: EntityFieldsTabId;
  relationships?: Snippet;
  profile?: Snippet;
  assets?: Snippet;
  maps?: Snippet;
  backlinks?: Snippet;
  entities?: Entity[];
  isMac?: boolean;
  onOpenEntity?: (entity: Entity, intent: OpenIntent) => void;
  beforeLeaveProfile?: () => Promise<boolean>;
  onClose: () => void;
} = $props();

let dialogEl = $state<HTMLElement | null>(null);
let tabListEl = $state<HTMLElement | null>(null);
let lastFocused: Element | null = null;
const currentTab = $derived(tabs.find((tab) => tab.id === activeTab) ?? tabs[0]);
$effect(() => {
  const el = dialogEl;
  if (!el) return;
  if (!lastFocused) lastFocused = document.activeElement;
  const frame = window.requestAnimationFrame(() => el.focus());
  return () => {
    window.cancelAnimationFrame(frame);
    const focused = lastFocused;
    lastFocused = null;
    if (focused instanceof HTMLElement && focused.isConnected) focused.focus();
  };
});

const panels: Record<EntityFieldsTabId, Snippet | undefined> = $derived({
  relationships,
  profile,
  assets,
  maps,
  backlinks,
});

let leaving = false;
async function leave(next?: EntityFieldsTabId) {
  if (leaving || (next && next === currentTab?.id)) return;
  if (currentTab?.id === "profile" && beforeLeaveProfile) {
    leaving = true;
    try {
      if (!(await beforeLeaveProfile())) return;
    } finally {
      leaving = false;
    }
  }
  if (next) activeTab = next;
  else onClose();
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === "Escape" && !event.defaultPrevented && !event.isComposing) {
    event.preventDefault();
    void leave();
    return;
  }
  trapModalTab(event, dialogEl);
}

function focusTab(index: number) {
  const buttons = tabListEl?.querySelectorAll<HTMLButtonElement>("[role='tab']") ?? [];
  const tab = tabs[index];
  if (!tab) return;
  void leave(tab.id).then(() => {
    if (activeTab === tab.id) buttons[index]?.focus();
  });
}

function onTabKeydown(event: KeyboardEvent) {
  const buttons = tabListEl?.querySelectorAll<HTMLButtonElement>("[role='tab']") ?? [];
  if (buttons.length === 0) return;
  const index = Array.from(buttons).findIndex((button) => button === event.target);
  if (index < 0) return;
  if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
    event.preventDefault();
    const next =
      event.key === "ArrowRight" ? (index + 1) % buttons.length : (index - 1 + buttons.length) % buttons.length;
    focusTab(next);
  } else if (event.key === "Home") {
    event.preventDefault();
    focusTab(0);
  } else if (event.key === "End") {
    event.preventDefault();
    focusTab(buttons.length - 1);
  }
}
</script>

<div class="modal-backdrop" role="presentation" onclick={() => void leave()} tabindex="-1">
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-labelledby="entity-fields-title"
    aria-describedby={subtitle ? "entity-fields-subtitle" : undefined}
    tabindex="-1"
    bind:this={dialogEl}
    onclick={(event) => event.stopPropagation()}
    onkeydown={onKeydown}>
    <div class="heading">
      <div class="heading-copy">
        <strong id="entity-fields-title">{title}</strong>
        {#if subtitle}
          <p id="entity-fields-subtitle" class="subtitle">{subtitle}</p>
        {/if}
      </div>
      <button type="button" class="close" aria-label={$messages.inspector.closeFields} onclick={() => void leave()}
        ><X size={16} strokeWidth={1.8} aria-hidden="true" /></button>
    </div>
    {#if tabs.length > 0}
      <div
        class="tabs"
        role="tablist"
        aria-label={$messages.inspector.fieldSections}
        tabindex="-1"
        bind:this={tabListEl}
        onkeydown={onTabKeydown}>
        {#each tabs as tab (tab.id)}
          {@const selected = currentTab?.id === tab.id}
          <button
            type="button"
            role="tab"
            id="entity-fields-tab-{tab.id}"
            aria-selected={selected}
            aria-controls="entity-fields-panel-{tab.id}"
            tabindex={selected ? 0 : -1}
            class="tab"
            class:selected
            onclick={() => void leave(tab.id)}>
            <span>{tab.label}</span>
          </button>
        {/each}
      </div>
    {/if}
    <div
      class="body"
      role="tabpanel"
      id="entity-fields-panel-{currentTab?.id}"
      aria-labelledby="entity-fields-tab-{currentTab?.id}"
      tabindex="0">
      {#if currentTab}
        {@const panel = panels[currentTab.id]}
        {#if panel}
          {@render panel()}
        {/if}
      {/if}
    </div>
    {#if dialogEl && onOpenEntity}
      {#key currentTab?.id}
        <EntityHoverCard
          owner={dialogEl}
          {entities}
          {isMac}
          onOpen={(entity, intent) => {
            onClose();
            onOpenEntity?.(entity, intent);
          }} />
      {/key}
    {/if}
    <div class="footer">
      {#if currentTab?.id === "profile" && beforeLeaveProfile}
        <p class="save-hint">{$ui("Save changes for each person or save when leaving.")}</p>
      {/if}
      <div class="footer-actions">
        <button type="button" class="primary-button" onclick={() => void leave()}>{$messages.inspector.done}</button>
      </div>
    </div>
  </div>
</div>

<style>
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 72;
  display: grid;
  place-items: center;
  padding: 24px;
  background: rgba(28, 26, 22, 0.42);
}
.dialog {
  display: flex;
  width: min(720px, 100%);
  min-width: 0;
  max-height: min(90vh, 920px);
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: var(--control-radius);
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.heading,
.footer {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 20px 24px 8px;
}
.heading-copy {
  min-width: 0;
  overflow-wrap: anywhere;
}
.heading strong {
  font: var(--type-subject);
  color: var(--ink);
}
.subtitle,
.save-hint {
  margin: 4px 0 0;
  font: var(--type-control);
  color: var(--secondary-ink);
}
.close,
.tab {
  min-height: var(--control-min-height);
  padding: 0;
  border: 0;
  color: var(--secondary-ink);
  background: transparent;
  font: var(--type-control);
  cursor: pointer;
}
.close {
  display: grid;
  place-items: center;
  min-width: var(--control-min-height);
  align-self: start;
}
.tabs {
  display: flex;
  flex: none;
  flex-wrap: wrap;
  gap: 0 24px;
  padding: 0 24px;
  border-bottom: 1px solid var(--line);
}
.tab {
  border-bottom: 2px solid transparent;
  padding-block: 10px;
}
.tab.selected {
  color: var(--link-ink);
  border-color: currentColor;
  font-weight: 600;
}
.close:hover,
.tab:hover {
  color: var(--ink);
}
.body {
  min-height: min(260px, 30vh);
  overflow: auto;
  padding: 0 16px 20px;
}
.footer-actions {
  margin-inline-start: auto;
}
.footer {
  padding: 14px 24px;
  border-top: 1px solid var(--line);
}
@media (max-width: 600px), (max-height: 550px) {
  .modal-backdrop {
    padding: 8px;
  }
  .heading,
  .tabs,
  .footer {
    padding-inline: 16px;
  }
  .body {
    padding-inline: 6px;
    min-height: 0;
  }
  .tabs {
    column-gap: 12px;
  }
  .dialog {
    max-height: calc(100dvh - 16px);
    overflow: auto;
  }
}
</style>
