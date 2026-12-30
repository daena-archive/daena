<script module lang="ts">
import type { EntityTypeColor, IconRef } from "$lib/project/client";

export interface TemplateGroup {
  id: string;
  label: string;
  options: {
    key: string;
    label: string;
    description: string;
    icon: IconRef;
    iconColor: EntityTypeColor;
  }[];
}
</script>

<script lang="ts">
import { ChevronRight, Search, X } from "@lucide/svelte";
import { onMount } from "svelte";
import EntityGlyph from "$lib/entity-colors/EntityGlyph.svelte";
import { ui } from "$lib/i18n/ui";

let {
  groups,
  query = $bindable(""),
  returnTo,
  onChoose,
}: {
  groups: TemplateGroup[];
  query?: string;
  returnTo?: string;
  onChoose: (key: string) => void;
} = $props();

let search: HTMLInputElement;
let list: HTMLElement;
let hint = $state("");
const normalize = (value: string) => value.normalize("NFKC").toLocaleLowerCase();
const matches = $derived.by(() => {
  const terms = normalize(query.trim()).split(/\s+/);
  if (!query.trim()) return groups;
  return groups.flatMap((group) => {
    const options = group.options.filter((option) => {
      const text = normalize(`${group.label} ${option.label}`);
      return terms.every((term) => text.includes(term));
    });
    return options.length ? [{ ...group, options }] : [];
  });
});

function rows() {
  return Array.from(list.querySelectorAll<HTMLButtonElement>("[data-template-key]"));
}

onMount(() => {
  const previous = returnTo && rows().find((button) => button.dataset.templateKey === returnTo);
  (previous || search).focus();
});

function clear() {
  query = "";
  search.focus();
}

function searchKey(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === "Enter") {
    event.preventDefault();
    const first = matches[0]?.options[0];
    if (first) onChoose(first.key);
  } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    rows()
      .at(event.key === "ArrowDown" ? 0 : -1)
      ?.focus();
  }
}

function rowKey(event: KeyboardEvent & { currentTarget: HTMLButtonElement }) {
  if (event.isComposing || !["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key))
    return;
  event.preventDefault();
  const buttons = rows();
  const current = event.currentTarget;
  if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
    // Follow the rendered columns, including wrapped labels and single-column windows.
    const rect = current.getBoundingClientRect();
    const direction = event.key === "ArrowRight" ? 1 : -1;
    let nearest: HTMLButtonElement | undefined;
    let distance = Infinity;
    for (const button of buttons) {
      const other = button.getBoundingClientRect();
      if ((other.left - rect.left) * direction <= 1) continue;
      const offset = Math.abs(other.top - rect.top);
      if (offset < distance) {
        nearest = button;
        distance = offset;
      }
    }
    nearest?.focus();
  } else if (event.key === "Home" || event.key === "End") {
    buttons.at(event.key === "Home" ? 0 : -1)?.focus();
  } else {
    const next = buttons.indexOf(current) + (event.key === "ArrowDown" ? 1 : -1);
    (buttons[next] ?? search).focus();
  }
}
</script>

<div class="template-search">
  <Search size={16} strokeWidth={1.8} aria-hidden="true" />
  <input
    bind:this={search}
    bind:value={query}
    role="searchbox"
    aria-label={$ui("Find a template")}
    placeholder={$ui("Find a template")}
    autocomplete="off"
    onkeydown={searchKey}
    oninput={() => (list.scrollTop = 0)} />
  {#if query}
    <button type="button" aria-label={$ui("Clear search")} onclick={clear}>
      <X size={16} strokeWidth={1.8} aria-hidden="true" />
    </button>
  {/if}
</div>

<div class="create-template-gallery" bind:this={list}>
  <div class="template-columns">
    {#each matches as group (group.id)}
      <section>
        <h3>{group.label}</h3>
        {#each group.options as option (option.key)}
          <button
            type="button"
            data-template-key={option.key}
            title={option.description}
            aria-describedby={`template-help-${option.key}`}
            onfocus={() => (hint = option.description)}
            onblur={() => (hint = "")}
            onkeydown={rowKey}
            onclick={() => onChoose(option.key)}>
            <EntityGlyph icon={option.icon} iconColor={option.iconColor} pluginId={group.id} size={16} box={18} />
            <span>{option.label}</span>
            <ChevronRight size={15} strokeWidth={1.8} aria-hidden="true" />
          </button>
          <span id={`template-help-${option.key}`} hidden>{option.description}</span>
        {/each}
      </section>
    {:else}
      <p role="status">{$ui("No matching templates")}</p>
    {/each}
  </div>
</div>
<div class="template-hint" aria-hidden="true">{hint}</div>

<style>
.template-search {
  display: flex;
  flex-shrink: 0;
  align-items: center;
  gap: 8px;
  min-height: max(44px, var(--control-min-height));
  margin: 0 32px;
  padding-inline: 12px 4px;
  border: 1px solid var(--control-border);
  border-radius: var(--control-radius);
  color: var(--secondary-ink);
  background: var(--surface);
}
.template-search:focus-within {
  border-color: var(--link-ink);
  box-shadow: 0 0 0 1px var(--link-ink);
}
.template-search input {
  flex: 1;
  min-width: 0;
  padding: 8px 0;
  outline: none;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: var(--type-row);
}
.template-search input::placeholder {
  opacity: 1;
  color: var(--secondary-ink);
  font-weight: 400;
}
button {
  display: grid;
  align-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--secondary-ink);
  cursor: pointer;
}
.template-search button {
  place-items: center;
  width: var(--control-min-height);
  height: var(--control-min-height);
  border-radius: var(--control-radius);
}
.create-template-gallery {
  min-height: 0;
  margin-top: 24px;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 0 32px;
}
.template-columns {
  columns: 2;
  column-gap: 40px;
}
.template-columns:has(> :only-child) {
  columns: 1;
}
section {
  break-inside: avoid;
  padding-bottom: 24px;
}
section:last-child {
  padding-bottom: 0;
}
h3 {
  margin: 0;
  padding-bottom: 4px;
  color: var(--link-ink);
  font: var(--type-row);
  font-weight: 600;
  overflow-wrap: anywhere;
}
section button {
  width: 100%;
  grid-template-columns: 18px minmax(0, 1fr) 16px;
  min-height: max(40px, var(--row-min-height));
  gap: 10px;
  padding: 6px 0;
  border-bottom: 1px solid var(--line);
  text-align: start;
  font: var(--type-row);
}
section button :global(.entity-glyph) {
  background: transparent;
}
section button span {
  color: var(--ink);
  overflow-wrap: anywhere;
}
button:hover,
button:focus-visible {
  background: var(--selection-bg);
}
button:focus-visible {
  outline: 2px solid var(--focus-ring-strong);
  outline-offset: -2px;
}
.template-hint,
p {
  color: var(--secondary-ink);
  font: var(--type-secondary);
  overflow-wrap: anywhere;
}
.template-hint {
  flex-shrink: 0;
  min-height: 40px;
  max-height: 20vh;
  overflow-y: auto;
  padding: 10px 32px 12px;
}
p {
  margin: 0;
  padding-block: 32px;
  text-align: center;
}
@media (max-width: 660px) {
  .template-columns {
    columns: 1;
  }
  .template-search {
    margin-inline: 18px;
  }
  .create-template-gallery,
  .template-hint {
    padding-inline: 18px;
  }
}
</style>
