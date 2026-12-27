<script lang="ts">
import { BookOpen, ChevronLeft, ChevronRight, Clock, Layers, Plus, RotateCcw, X } from "@lucide/svelte";
import { tick, type Snippet } from "svelte";
import { ui } from "$lib/i18n/ui";
import EntityIcon from "$lib/entity-icons/EntityIcon.svelte";
import type { HomeCreation, Target } from "../ProjectHome.svelte";
import HomeIconPicker from "./HomeIconPicker.svelte";
import OrderRow from "./OrderRow.svelte";
import { resetHome, type Destination, type HomeLayout, type HomeSection } from "./layout";

let { draft = $bindable(), projectName, creation, heading, resolve, glyph, failure, save, cancel }: {
  draft: HomeLayout;
  projectName: string;
  creation: HomeCreation;
  heading: (section: HomeSection) => string;
  resolve: (item: Destination) => Target | undefined;
  glyph: Snippet<[Destination, Target | undefined]>;
  failure: string;
  save: () => void;
  cancel: () => void;
} = $props();

type View = "layout" | "section" | "choose" | "shortcut";
let view = $state<View>("layout");
let active = $state("start");
let item = $state<Destination>();
let query = $state("");
let title: HTMLElement;
let content: HTMLElement;
const start = $derived(draft.sections.find((s) => s.id === "start")!);
const section = $derived(draft.sections.find((s) => s.id === active) ?? start);
const titles = $derived({
  layout: $ui("Customize Home"), section: $ui("Edit section"),
  choose: $ui("Quick access templates"), shortcut: $ui("Edit shortcut"),
});
const help = $derived({
  layout: $ui("Your layout for {0} on this device.", projectName),
  section: $ui("Changes appear in the preview. Save the layout to keep them."),
  choose: $ui("Select the templates you want on Home. Removing a shortcut leaves its template intact."),
  shortcut: $ui("Leave the label blank to use the template name."),
});

async function show(next: View) {
  view = next;
  query = "";
  await tick();
  content.scrollTop = 0;
  title.focus();
}

export function edit(s: HomeSection) {
  active = s.id;
  void show("section");
}

export function back() {
  if (view === "layout") cancel();
  else if (view === "choose" && query) query = "";
  else void show(view === "shortcut" ? "section" : "layout");
}

const groups = $derived.by(() => {
  const matches = new Map<string, Destination[]>();
  const term = query.trim().toLocaleLowerCase();
  for (const template of creation.templates) {
    if (![template.group, template.name, template.label].some((name) => name.toLocaleLowerCase().includes(term))) continue;
    if (!matches.has(template.group)) matches.set(template.group, []);
    matches.get(template.group)!.push({ kind: "template", key: template.key });
  }
  if (creation.hasTemplates && $ui("All templates").toLocaleLowerCase().includes(term))
    matches.set($ui("Template gallery"), [{ kind: "gallery", key: "all" }]);
  return matches;
});

function name(entry: Destination) {
  return entry.label?.trim() || resolve(entry)?.label || $ui("Unavailable shortcut");
}

function toggle(items: Destination[], target: Destination) {
  const i = items.findIndex((entry) => entry.key === target.key && entry.kind === target.kind);
  if (i < 0) {
    const gallery = items.findIndex((entry) => entry.kind === "gallery");
    items.splice(gallery < 0 ? items.length : gallery, 0, target);
  } else items.splice(i, 1);
}

function shortcut(entry: Destination) {
  item = entry;
  void show("shortcut");
}
</script>

{#snippet switcher(obj: HomeLayout | HomeSection, label: string, blocked = false)}
  <button type="button" class="switch" role="switch" aria-label={label} disabled={blocked}
    aria-checked={!blocked && ("activity" in obj ? obj.activity : obj.visible)}
    onclick={() => { if ("activity" in obj) obj.activity = !obj.activity; else obj.visible = !obj.visible; }}>
    <span></span>
  </button>
{/snippet}

{#snippet remove(items: Destination[], index: number)}
  <button type="button" class="icon" aria-label={$ui("Remove {0}", name(items[index]))}
    onclick={() => items.splice(index, 1)}><X size={15} aria-hidden="true" /></button>
{/snippet}

<aside class="home-editor" aria-label={$ui("Customize Home")}>
  <header>
    <div class="line">
      {#if view !== "layout"}
        <button type="button" class="icon" aria-label={$ui("Back")} onclick={back}><ChevronLeft size={16} /></button>
      {/if}
      <h2 tabindex="-1" bind:this={title}>{titles[view]}</h2>
      <button type="button" class="icon" aria-label={$ui("Cancel customization")} onclick={cancel}><X size={16} /></button>
    </div>
    <p>{help[view]}</p>
  </header>
  <div class="content" bind:this={content}>
    {#if view === "layout"}
      <div class="line master">
        <div>
          <h3>{$ui("Show recent activity")}</h3>
          <p>{$ui("Show or hide both sections that use your edit history.")}</p>
        </div>
        {@render switcher(draft, $ui("Show recent activity"))}
      </div>
      <div class="line group">
        <h3>{$ui("Sections")}</h3>
      </div>
      <p>{$ui("Drag or use the arrows to reorder. Select a name to edit it.")}</p>
      <div class="list">
        {#each draft.sections as s, index (s.id)}
          {@const blocked = !draft.activity && (s.kind === "continue" || s.kind === "recent")}
          {@const Icon = s.kind === "continue" ? BookOpen : s.kind === "recent" ? Clock : Layers}
          <OrderRow items={draft.sections} {index} label={heading(s)}>
            <button type="button" class="edit" class:muted={blocked || !s.visible} onclick={() => edit(s)}>
              {#if s.icon}<EntityIcon icon={{ kind: "catalog", id: s.icon }} size={16} />{:else}<Icon size={16} />{/if}
              <span><strong>{heading(s)}</strong>
                <small>{blocked ? $ui("Recent activity is off") : s.kind === "templates"
                  ? $ui("{0} shortcuts", s.items.length) : $ui("Edit section")} <ChevronRight size={11} /></small>
              </span>
            </button>
            {#snippet action()}{@render switcher(s, heading(s), blocked)}{/snippet}
          </OrderRow>
        {/each}
      </div>
      {#if start.kind === "templates"}
        <div class="line group">
          <h3>{$ui("Quick access templates")}</h3>
          <button type="button" onclick={() => { active = start.id; void show("choose"); }}>
            <Plus size={14} /> {$ui("Choose")}
          </button>
        </div>
        <div class="list">
          {#each start.items as entry, index (entry)}
            <div class="line simple">
              <button type="button" class="edit" onclick={() => { active = start.id; shortcut(entry); }}>
                {@render glyph(entry, resolve(entry))}<strong>{name(entry)}</strong>
              </button>
              {@render remove(start.items, index)}
            </div>
          {/each}
        </div>
      {/if}
    {:else if view === "choose" && section.kind === "templates"}
      {@const items = section.items}
      <label>{$ui("Find a template")}
        <input class="control-field" type="search" bind:value={query} />
      </label>
      {#each [...groups] as [group, options]}
        <h3 class="group">{group}</h3>
        <div class="list">
          {#each options as option (option.key)}
            {@const target = resolve(option)}
            <label class="choice">
              {@render glyph(option, target)}
              <span>{target?.name}</span>
              <input type="checkbox" class="choice-input"
                checked={items.some((entry) => entry.kind === option.kind && entry.key === option.key)}
                onchange={() => toggle(items, option)} />
            </label>
          {/each}
        </div>
      {:else}
        <p role="status">{$ui("No matching templates.")}</p>
        {#if query}<button type="button" onclick={() => query = ""}>{$ui("Clear search")}</button>{/if}
      {/each}
    {:else if view === "section"}
      <label>{$ui("Section title")}
        <input class="control-field" type="text" placeholder={heading({ ...section, title: "" })} bind:value={section.title} />
      </label>
      {#if section.kind === "templates"}
        {@const items = section.items}
        <div class="line group">
          <h3>{$ui("Templates")}</h3>
          <button type="button" onclick={() => show("choose")}><Plus size={14} /> {$ui("Choose templates")}</button>
        </div>
        <div class="list">
          {#each items as entry, index (entry)}
            {@const target = resolve(entry)}
            <OrderRow {items} {index} label={name(entry)}>
              <button type="button" class="edit" onclick={() => shortcut(entry)}>
                {@render glyph(entry, target)}
                <span><strong>{name(entry)}</strong>
                  <small>{target ? $ui("Edit label or icon") : $ui("Destination unavailable")}</small>
                </span>
              </button>
              {#snippet action()}{@render remove(items, index)}{/snippet}
            </OrderRow>
          {/each}
        </div>
      {/if}
      <HomeIconPicker label={$ui("Heading icon")} bind:value={section.icon} />
    {:else if view === "shortcut" && item}
      {@const target = resolve(item)}
      <label>{$ui("Shortcut label")}
        <input class="control-field" type="text" placeholder={target?.label} bind:value={item.label} />
      </label>
      <p>{target?.label ?? $ui("Destination unavailable")}</p>
      <HomeIconPicker label={$ui("Shortcut icon")} bind:value={item.icon} />
    {/if}
  </div>
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
  <footer>
    {#if view === "layout"}
      <button type="button" class="reset" onclick={() => draft = resetHome(draft, creation.shortcuts.map((s) => s.key))}>
        <RotateCcw size={14} /> {$ui("Reset layout")}
      </button>
      <button type="button" class="quiet-button" onclick={cancel}>{$ui("Cancel")}</button>
      <button type="button" class="primary-button" onclick={save}>{failure ? $ui("Retry") : $ui("Save layout")}</button>
    {:else}
      {#if view === "choose" && section.kind === "templates"}
        <span>{$ui("{0} selected", section.items.length)}</span>
        <button type="button" onclick={() => show("section")}>{$ui("Order & icons")}</button>
      {/if}
      <button type="button" class="primary-button" onclick={() => show(view === "shortcut" ? "section" : "layout")}>
        {$ui("Done")}
      </button>
    {/if}
  </footer>
</aside>

<style>
.home-editor {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  background: var(--surface);
  border-inline-start: 1px solid var(--line);
  color: var(--ink);
  font: var(--type-control);
  overflow-wrap: anywhere;
}
header, .content, footer { padding: 18px 22px; }
header, .master { border-bottom: 1px solid var(--line); }
.master { padding-bottom: 16px; }
.content { overflow: auto; flex: 1; }
.line, footer, .choice, button:not(.primary-button, .quiet-button) {
  display: flex;
  align-items: center;
  gap: 8px;
}
.line { justify-content: space-between; }
footer {
  border-top: 1px solid var(--line);
  padding: 14px 18px;
  flex-wrap: wrap;
  justify-content: flex-end;
}
.reset, footer > span { margin-inline-end: auto; }
h2, h3, p { margin: 0; }
h2 { font: var(--type-section); font-size: 1.4375rem; flex: 1; letter-spacing: -.025em; }
h3 { font: var(--type-row); font-weight: 650; }
p, footer > span { color: var(--secondary-ink); font-weight: 400; }
p { margin-top: 5px; }
.failure { color: var(--danger); padding: 8px 20px; }
.group { margin-top: 18px; }
.list { border-top: 1px solid var(--line); margin-top: 8px; }
button:not(.primary-button, .quiet-button) {
  color: var(--link-ink);
  background: transparent;
  border: none;
  padding: 0;
  cursor: pointer;
  font: inherit;
  font-weight: 600;
  text-align: start;
  min-height: var(--control-min-height);
}
button:enabled:hover:not(.primary-button, .quiet-button) { background: var(--selection-bg); }
button.icon { width: 28px; justify-content: center; color: var(--secondary-ink); }
button.edit { flex: 1; padding-block: 6px; min-width: 0; }
.edit strong { color: var(--ink); font-weight: 600; }
.edit.muted, .muted strong { color: var(--secondary-ink); }
small { display: block; margin-top: 2px; font: var(--type-secondary); font-weight: 500; }
.home-editor :global(svg) { flex: none; }
button.switch { padding-inline-start: 6px; }
.switch span { width: 34px; padding: 3px; background: var(--control-border); border-radius: 16px; box-sizing: border-box; }
.switch span::before { display: block; content: ""; width: 14px; height: 14px; background: var(--surface); border-radius: 50%; }
.switch[aria-checked="true"] span { background: var(--action-bg); }
.switch[aria-checked="true"] span::before { margin-inline-start: auto; background: var(--action-ink); }
.switch:disabled { opacity: .45; cursor: default; }
label { font-weight: 600; }
input.control-field { margin-top: 7px; background: var(--surface); }
.simple, .choice {
  min-height: 41px;
  border-bottom: 1px solid var(--line);
}
.choice { cursor: pointer; font-weight: 500; }
.choice span { flex: 1; }
@media (pointer: coarse) { button.icon { width: 44px; } }
@container workbench (max-width: 440px) {
  header, .content, footer { padding: 10px 12px; }
}
</style>
