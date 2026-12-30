<script lang="ts">
import { ui } from "$lib/i18n/ui";
import { onMount, tick } from "svelte";
import { Clock3, Command, Compass, FileText, Plus, Search, X } from "@lucide/svelte";
import { openIntent, type OpenIntent } from "$lib/navigation/open-intent";
import { groupQuickOpenItems, moveQuickOpenIndex, type QuickOpenItem } from "$lib/quick-open/model";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary.ts";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";
import { DEFAULT_TYPE_COLOR } from "$lib/entity-colors/presets";
import { trapModalTab } from "./modalFocus";

interface Props {
  query: string;
  items: QuickOpenItem[];
  loading: boolean;
  isMac: boolean;
  onQueryChange: (query: string) => void;
  onSelect: (item: QuickOpenItem, intent: OpenIntent) => void;
  onClose: () => void;
}

let { query, items, loading, isMac, onQueryChange, onSelect, onClose }: Props = $props();
let dialog = $state<HTMLElement | null>(null);
let searchInput = $state<HTMLInputElement | null>(null);
let results = $state<HTMLElement | null>(null);
let activeId = $state<string | null>(null);
let groups = $derived(groupQuickOpenItems(items));
let orderedItems = $derived(groups.flatMap((group) => group.items));

// A late search result or namesake excerpt can change the order under the cursor.
let activeIndex = $derived(
  orderedItems.length
    ? Math.max(
        0,
        orderedItems.findIndex((item) => item.id === activeId),
      )
    : -1,
);

$effect(() => {
  void query;
  activeId = null;
  if (results) results.scrollTop = 0;
});

onMount(() => {
  const returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  void tick().then(() => searchInput?.focus());
  return () => {
    // Restore before the shell routes a selection. A later focus can reactivate the source group.
    returnFocus?.focus({ preventScroll: true });
  };
});

function supportsSide(item?: QuickOpenItem) {
  const kind = item?.action.kind;
  return kind === "entity" || kind === "map-feature" || kind === "destination";
}

function itemIcon(item: QuickOpenItem) {
  if (item.action.kind === "entity") return item.category === "Recent" ? Clock3 : FileText;
  if (item.action.kind === "destination") return Compass;
  if (item.action.kind === "create") return Plus;
  return Command;
}

function handleKeydown(event: KeyboardEvent) {
  if (event.isComposing || event.defaultPrevented) return;
  if (event.key === "Escape") {
    event.preventDefault();
    event.stopPropagation();
    onClose();
    return;
  }
  if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key) && orderedItems.length) {
    event.preventDefault();
    const next =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? orderedItems.length - 1
          : moveQuickOpenIndex(activeIndex, event.key === "ArrowDown" ? 1 : -1, orderedItems.length);
    activeId = orderedItems[next].id;
    const focusRow = event.target instanceof Element && event.target.closest(".quick-open-row");
    // Revealing the side action can wrap a long label. Measure the finished row.
    void tick().then(() => {
      const row = results?.querySelector<HTMLButtonElement>('[aria-selected="true"]');
      if (focusRow) row?.focus({ preventScroll: true });
      row?.scrollIntoView({ block: "nearest" });
    });
    return;
  }
  if (
    event.key === "Enter" &&
    (event.target === searchInput || (event.target instanceof Element && event.target.matches(".quick-open-item"))) &&
    orderedItems[activeIndex]
  ) {
    event.preventDefault();
    onSelect(orderedItems[activeIndex], openIntent(event, isMac));
    return;
  }
  trapModalTab(event, dialog);
}
function enterHint(intent: OpenIntent, mac: boolean) {
  if (intent === "new-tab") return mac ? ["⌘↵", "Command+Enter"] : ["Ctrl+Enter", "Control+Enter"];
  if (intent === "side") return mac ? ["⌥↵", "Option+Enter"] : ["Alt+Enter", "Alt+Enter"];
  return ["↵", "Enter"];
}
</script>

{#snippet enter(intent: OpenIntent)}
  {@const [keys, words] = enterHint(intent, isMac)}
  <kbd aria-hidden="true">{keys}</kbd><span class="sr-only">{$ui(words)}</span>
{/snippet}

<div class="quick-open-backdrop" role="presentation" onclick={onClose}>
  <div
    bind:this={dialog}
    class="quick-open"
    role="dialog"
    aria-modal="true"
    aria-labelledby="quick-open-title"
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
    onkeydown={handleKeydown}>
    <header class="quick-open-search">
      <Search size={18} strokeWidth={1.8} aria-hidden="true" />
      <label class="sr-only" for="quick-open-query" id="quick-open-title">{$ui("Quick Open")}</label>
      <input
        bind:this={searchInput}
        id="quick-open-query"
        value={query}
        role="combobox"
        aria-expanded="true"
        aria-autocomplete="list"
        aria-controls="quick-open-results"
        aria-activedescendant={activeIndex >= 0 ? `quick-open-item-${activeIndex}` : undefined}
        autocomplete="off"
        placeholder={$ui("Find entries, destinations, templates, and commands")}
        oninput={(event) => onQueryChange(event.currentTarget.value)} />
      {#if query}
        <button
          class="clear-query"
          type="button"
          aria-label={$ui("Clear query")}
          onclick={() => {
            onQueryChange("");
            searchInput?.focus();
          }}>
          <X size={15} strokeWidth={1.8} aria-hidden="true" />
        </button>
      {/if}
      <kbd>{$ui("Esc")}</kbd>
    </header>

    <div
      bind:this={results}
      id="quick-open-results"
      class="quick-open-results"
      role="listbox"
      aria-label={$ui("Quick Open results")}>
      {#if loading}<div class="quick-open-loading" role="status">{$ui("Searching project…")}</div>{/if}
      {#each groups as group}
        <section class="quick-open-group" role="group" aria-labelledby={`quick-open-${group.category.toLowerCase()}`}>
          <h2 id={`quick-open-${group.category.toLowerCase()}`}>{$ui(group.category)}</h2>
          {#each group.items as item (item.id)}
            {@const index = orderedItems.indexOf(item)}
            {@const Icon = itemIcon(item)}
            {@const showSide = index === activeIndex && supportsSide(item)}
            <div class="quick-open-row" class:active={index === activeIndex}>
              <button
                id={`quick-open-item-${index}`}
                type="button"
                role="option"
                aria-selected={index === activeIndex}
                class="quick-open-item"
                onfocus={() => (activeId = item.id)}
                onmousemove={(event) => {
                  if (event.movementX || event.movementY) activeId = item.id;
                }}
                onmousedown={(event) => {
                  if (event.button === 1) event.preventDefault();
                }}
                onauxclick={(event) => {
                  if (event.button === 1) onSelect(item, "new-tab");
                }}
                onclick={(event) => onSelect(item, openIntent(event, isMac))}>
                <span class="quick-open-icon">
                  {#if item.icon}<EntityGlyph
                      icon={item.icon}
                      iconColor={item.iconColor ?? DEFAULT_TYPE_COLOR}
                      pluginId={item.pluginId}
                      size={16}
                      box={28} />{:else}<Icon size={16} strokeWidth={1.8} aria-hidden="true" />{/if}
                </span>
                <span><strong>{item.label}</strong><small>{item.description}</small></span>
                {#if index === activeIndex && !showSide}<kbd>↵</kbd>{/if}
              </button>
              {#if showSide}
                <button
                  class="open-side"
                  type="button"
                  aria-label={`${ENTITY_ACTIONS.openToSide} · ${item.label}`}
                  onclick={() => onSelect(item, "side")}>{ENTITY_ACTIONS.openToSide}</button>
              {/if}
            </div>
          {/each}
        </section>
      {/each}
      {#if !loading && orderedItems.length === 0}<div class="quick-open-empty" role="status">
          <strong>{$ui("No matches")}</strong><span>{$ui("Try another name, destination, or command.")}</span>
        </div>{/if}
    </div>
    <footer>
      <span
        ><kbd aria-hidden="true">↑</kbd><kbd aria-hidden="true">↓</kbd><span class="sr-only"
          >{$ui("Up")} / {$ui("Down")}</span>
        {$ui("Navigate")}</span>
      <span>{@render enter("current")} {$ui("Open")}</span>
      <span>{@render enter("new-tab")} {$ui("New tab")}</span>
      {#if supportsSide(orderedItems[activeIndex])}
        <span>{@render enter("side")} {$ui(ENTITY_ACTIONS.openToSide)}</span>
      {/if}
      <span><kbd>{$ui("Esc")}</kbd> {$ui("Close")}</span>
    </footer>
  </div>
</div>

<style>
.quick-open-backdrop {
  position: fixed;
  inset: 0;
  z-index: 90;
  display: grid;
  align-items: start;
  justify-items: center;
  grid-template-columns: minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr);
  padding: min(14vh, 120px) 20px 20px;
  background: var(--modal-scrim);
  backdrop-filter: blur(3px);
}
.quick-open {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  grid-template-columns: minmax(0, 1fr);
  width: min(680px, 100%);
  max-height: min(680px, 100%);
  overflow: hidden;
  border: 1px solid var(--line-strong);
  border-radius: 14px;
  outline: 0;
  background: var(--surface);
  box-shadow: var(--shadow-lg);
}
.quick-open-search {
  display: flex;
  min-height: 58px;
  align-items: center;
  gap: 11px;
  padding: 0 16px;
  border-bottom: 1px solid var(--line);
  color: var(--secondary-ink);
}
.quick-open-search:focus-within {
  box-shadow: inset 0 -3px 0 var(--focus-ring);
}
.quick-open-search input {
  min-width: 0;
  flex: 1;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--ink);
  font-size: 0.9375rem;
}
.quick-open-search input::placeholder {
  color: var(--secondary-ink);
  opacity: 1;
}
.clear-query {
  display: grid;
  width: var(--control-min-height);
  height: var(--control-min-height);
  padding: 0;
  place-items: center;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
}
.clear-query:hover {
  background: var(--surface-muted);
  color: var(--ink);
}
kbd {
  padding: 2px 6px;
  border: 1px solid var(--line);
  border-radius: 5px;
  background: var(--canvas);
  color: var(--secondary-ink);
  font: var(--type-secondary);
  box-shadow: 0 1px 0 var(--line);
}
.quick-open-results {
  min-height: 0;
  max-height: 530px;
  overscroll-behavior: contain;
  overflow-y: auto;
  padding: 8px;
}
.quick-open-group + .quick-open-group {
  margin-top: 7px;
}
.quick-open-group h2 {
  margin: 0;
  padding: 6px 10px 4px;
  color: var(--secondary-ink);
  font: var(--type-secondary);
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
.quick-open-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  border-radius: var(--control-radius);
}
.quick-open-row:hover {
  background: var(--canvas);
}
.quick-open-row.active {
  box-shadow: inset 3px 0 var(--link-ink);
  background: var(--selection-bg);
}
.quick-open-row.active small {
  color: var(--ink);
}
.open-side {
  min-height: var(--control-min-height);
  margin-inline-end: 8px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  padding: 5px 10px;
  background: var(--surface);
  color: var(--link-ink);
  font: var(--type-control);
  font-weight: 600;
  cursor: pointer;
}
.open-side:hover {
  border-color: currentColor;
}
.quick-open-item {
  display: grid;
  min-width: 0;
  min-height: 50px;
  grid-template-columns: 32px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border: 0;
  border-radius: var(--control-radius);
  background: transparent;
  color: var(--ink);
  text-align: start;
  cursor: pointer;
  scroll-margin-block: 4px;
}
.quick-open-item:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: -2px;
}
.quick-open-icon {
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border-radius: var(--control-radius);
  background: var(--canvas);
  color: var(--link-ink);
}
.quick-open-item strong,
.quick-open-item small {
  display: block;
  overflow-wrap: anywhere;
}
.quick-open-item strong {
  font: var(--type-control);
  font-weight: 600;
}
.quick-open-item small {
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
.quick-open-loading,
.quick-open-empty {
  padding: 28px 18px;
  color: var(--secondary-ink);
  text-align: center;
  font: var(--type-control);
}
.quick-open-empty strong,
.quick-open-empty span {
  display: block;
}
.quick-open-empty strong {
  margin-bottom: 5px;
  color: var(--ink);
}
footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 12px;
  min-height: 38px;
  padding: 6px 12px;
  border-top: 1px solid var(--line);
  background: var(--canvas);
  color: var(--secondary-ink);
  font: var(--type-secondary);
}
footer > span {
  display: flex;
  align-items: center;
  gap: 4px;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
}
@media (max-width: 760px) {
  .quick-open-backdrop {
    align-items: stretch;
    padding: 10px;
  }
  .quick-open {
    width: 100%;
    max-height: calc(100vh - 20px);
  }
  .quick-open-results {
    max-height: none;
  }
}
@media (max-width: 540px) {
  .quick-open-search > kbd {
    display: none;
  }
  .quick-open-search input::placeholder {
    font: var(--type-control);
    text-overflow: ellipsis;
  }
}
@media (max-width: 460px) {
  .quick-open-row {
    grid-template-columns: minmax(0, 1fr);
  }
  .open-side {
    justify-self: start;
    margin: 0 0 8px 50px;
  }
}
@media (forced-colors: active) {
  .quick-open-row.active {
    border-inline-start: 3px solid Highlight;
  }
}
</style>
