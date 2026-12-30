<script lang="ts">
import {
  BookOpen,
  Link,
  NotebookPen,
  Trash2,
  ChevronLeft,
  ChevronRight,
  Clock,
  Layers,
  Plus,
  RotateCcw,
  X,
} from "@lucide/svelte";
import { tick, type Snippet } from "svelte";
import { ui } from "$lib/i18n/ui";
import EntityIcon from "$lib/entity-icons/EntityIcon.svelte";
import type { HomeCreation, Target } from "../ProjectHome.svelte";
import AsyncEntityPicker from "$lib/entity-lifecycle/AsyncEntityPicker.svelte";
import type { AsyncEntitySearchFn } from "$lib/entity-lifecycle/asyncEntityQuery";
import HomeIconPicker from "./HomeIconPicker.svelte";
import OrderRow from "./OrderRow.svelte";
import { resetHome, type Destination, type HomeLayout, type HomeSection } from "./layout";

let {
  choices,
  search,
  draft = $bindable(),
  projectName,
  creation,
  heading,
  resolve,
  glyph,
  failure,
  save,
  cancel,
  requestClose,
}: {
  choices: { kind: Destination["kind"]; label: string; options: { key: string; name: string }[] }[];
  search: AsyncEntitySearchFn;
  draft: HomeLayout;
  projectName: string;
  creation: HomeCreation;
  heading: (section: HomeSection) => string;
  resolve: (item: Destination) => Target | undefined;
  glyph: Snippet<[Destination, Target | undefined]>;
  failure: string;
  save: () => void;
  cancel: () => void;
  requestClose: () => Promise<boolean>;
} = $props();

type View = "layout" | "section" | "choose" | "shortcut" | "widgets" | "button" | "remove";
let view = $state<View>("layout");
let active = $state("start");
let item = $state<Destination>();
let button = $state<Destination>({ kind: "entry", key: "" });
const destination = $derived(resolve(button));
const widgets = $derived([
  {
    kind: "buttons",
    icon: Link,
    label: $ui("Custom buttons"),
    help: $ui("Add shortcuts to entries, workspaces or actions."),
  },
  {
    kind: "note",
    icon: NotebookPen,
    label: $ui("Project note"),
    help: $ui("Leave yourself a reminder or a writing prompt."),
  },
  {
    kind: "templates",
    icon: Layers,
    label: $ui("Template list"),
    help: $ui("Group new entries by what you use them for."),
  },
] as const);
let query = $state("");
let title: HTMLElement;
let content: HTMLElement;
const start = $derived(draft.sections.find((s) => s.id === "start")!);
const section = $derived(draft.sections.find((s) => s.id === active) ?? start);
const titles = $derived({
  widgets: $ui("Add a widget"),
  button: item ? $ui("Edit button") : $ui("Add button"),
  remove: $ui("Remove widget"),
  layout: $ui("Customize Home"),
  section: $ui("Edit {0}", heading(section)),
  choose: $ui("Quick access templates"),
  shortcut: $ui("Edit shortcut"),
});
const help = $derived({
  widgets: $ui("You can rename and move each widget."),
  button: $ui("Choose a destination, then a short label and a recognizable icon."),
  remove: $ui("Saving the layout will delete the note “{0}” from this device.", heading(section)),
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
  if (view === "layout") void requestClose();
  else if (view === "choose" && query) query = "";
  else void show(["shortcut", "button", "remove"].includes(view) ? "section" : "layout");
}

const groups = $derived.by(() => {
  const matches = new Map<string, Destination[]>();
  const term = query.trim().toLocaleLowerCase();
  for (const template of creation.templates) {
    if (![template.group, template.name, template.label].some((name) => name.toLocaleLowerCase().includes(term)))
      continue;
    if (!matches.has(template.group)) matches.set(template.group, []);
    matches.get(template.group)!.push({ kind: "template", key: template.key });
  }
  if (creation.hasTemplates && $ui("All templates").toLocaleLowerCase().includes(term))
    matches.set($ui("Template gallery"), [{ kind: "gallery", key: "all" }]);
  return matches;
});

function name(entry: Destination) {
  const label = entry.label?.trim() || resolve(entry)?.label;
  if (label) return label;
  if (entry.kind === "entry") return $ui("Entry unavailable");
  if (entry.kind === "workspace") return $ui("Workspace unavailable");
  if (entry.kind === "template") return $ui("Template unavailable");
  return $ui("Unavailable shortcut");
}

function toggle(items: Destination[], target: Destination) {
  const i = items.findIndex((entry) => entry.key === target.key && entry.kind === target.kind);
  if (i < 0) {
    const gallery = items.findIndex((entry) => entry.kind === "gallery");
    items.splice(gallery < 0 ? items.length : gallery, 0, target);
  } else items.splice(i, 1);
}

function addWidget(kind: "templates" | "buttons" | "note") {
  const base = { id: crypto.randomUUID(), visible: true };
  draft.sections.push(kind === "note" ? { ...base, kind, text: "" } : { ...base, kind, items: [] });
  active = base.id;
  void show("section");
}

function removeWidget() {
  if (section.kind === "note" && section.text.trim() && view !== "remove") {
    void show("remove");
    return;
  }
  draft.sections = draft.sections.filter((s) => s.id !== active);
  active = "start";
  void show("layout");
}

function editButton(entry?: Destination) {
  item = entry;
  button = entry ? { ...entry } : { kind: "entry", key: "" };
  void show("button");
}

function applyButton() {
  if (section.kind !== "buttons" || !destination) return;
  const index = item ? section.items.indexOf(item) : -1;
  if (index >= 0) section.items[index] = button;
  else section.items.push(button);
  void show("section");
}

function sectionHint(s: HomeSection) {
  if (s.kind === "templates") return s.items.length === 1 ? $ui("1 shortcut") : $ui("{0} shortcuts", s.items.length);
  if (s.kind === "buttons" && !s.items.length) return $ui("Hidden until you add a button.");
  if (s.kind === "buttons") return s.items.length === 1 ? $ui("1 button") : $ui("{0} buttons", s.items.length);
  return s.kind === "note" ? $ui("Edit note") : $ui("Edit section");
}

function shortcut(entry: Destination) {
  item = entry;
  void show("shortcut");
}
</script>

{#snippet switcher(obj: HomeLayout | HomeSection, label: string, blocked = false)}
  <button
    type="button"
    class="switch"
    role="switch"
    aria-label={label}
    disabled={blocked}
    aria-checked={!blocked && ("activity" in obj ? obj.activity : obj.visible)}
    onclick={() => {
      if ("activity" in obj) obj.activity = !obj.activity;
      else obj.visible = !obj.visible;
    }}>
    <span></span>
  </button>
{/snippet}

{#snippet remove(items: Destination[], index: number)}
  <button
    type="button"
    class="icon"
    aria-label={$ui("Remove {0}", name(items[index]))}
    onclick={() => items.splice(index, 1)}><X size={15} aria-hidden="true" /></button>
{/snippet}

<aside class="home-editor" aria-label={$ui("Customize Home")}>
  <header>
    <div class="line">
      {#if view !== "layout"}
        <button type="button" class="icon" aria-label={$ui("Back")} onclick={back}><ChevronLeft size={16} /></button>
      {/if}
      <h2 tabindex="-1" bind:this={title}>{titles[view]}</h2>
      <button type="button" class="icon" aria-label={$ui("Close customization")} onclick={() => void requestClose()}
        ><X size={16} /></button>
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
        <button type="button" onclick={() => show("widgets")}><Plus size={14} /> {$ui("Add widget")}</button>
      </div>
      <p>{$ui("Drag or use the arrows to reorder. Select a name to edit it.")}</p>
      <div class="list">
        {#each draft.sections as s, index (s.id)}
          {@const blocked = !draft.activity && (s.kind === "continue" || s.kind === "recent")}
          {@const Icon =
            s.kind === "continue"
              ? BookOpen
              : s.kind === "recent"
                ? Clock
                : s.kind === "note"
                  ? NotebookPen
                  : s.kind === "buttons"
                    ? Link
                    : Layers}
          <OrderRow items={draft.sections} {index} label={heading(s)}>
            <button type="button" class="edit" class:muted={blocked || !s.visible} onclick={() => edit(s)}>
              {#if s.icon}<EntityIcon icon={{ kind: "catalog", id: s.icon }} size={16} />{:else}<Icon size={16} />{/if}
              <span
                ><strong>{heading(s)}</strong>
                <small>{blocked ? $ui("Recent activity is off") : sectionHint(s)} <ChevronRight size={11} /></small>
              </span>
            </button>
            {#snippet action()}{@render switcher(s, heading(s), blocked)}{/snippet}
          </OrderRow>
        {/each}
      </div>
      {#if start.kind === "templates"}
        <div class="line group">
          <h3>{$ui("Quick access templates")}</h3>
          <button
            type="button"
            onclick={() => {
              active = start.id;
              void show("choose");
            }}>
            <Plus size={14} />
            {$ui("Choose")}
          </button>
        </div>
        <div class="list">
          {#each start.items as entry, index (entry)}
            <div class="line simple">
              <button
                type="button"
                class="edit"
                onclick={() => {
                  active = start.id;
                  shortcut(entry);
                }}>
                {@render glyph(entry, resolve(entry))}
                <span
                  ><strong>{name(entry)}</strong>{#if !resolve(entry)}<small>{$ui("Destination unavailable")}</small
                    >{/if}</span>
              </button>
              {@render remove(start.items, index)}
            </div>
          {/each}
        </div>
      {/if}
      {#if draft.sections.some((s) => s.kind === "note" && s.text.trim())}
        <p>{$ui("Reset keeps your notes as hidden sections.")}</p>
      {/if}
    {:else if view === "widgets"}
      {#each widgets as widget}
        {@const Icon = widget.icon}
        <button type="button" class="widget" onclick={() => addWidget(widget.kind)}>
          <Icon size={18} />
          <span><strong>{widget.label}</strong><small>{widget.help}</small></span>
          <ChevronRight size={15} />
        </button>
      {/each}
    {:else if view === "remove" && section.kind === "note"}
      <p class="note-copy">{section.text}</p>
    {:else if view === "button"}
      <label
        >{$ui("Open")}
        <select
          class="control-field"
          value={button.kind === "entry" ? "entry" : button.kind + ":" + button.key}
          onchange={(event) => {
            const value = event.currentTarget.value;
            const kind = value.split(":")[0] as Destination["kind"];
            button = { kind, key: value === "entry" ? "" : value.slice(kind.length + 1) };
          }}>
          <option value="entry">{$ui("Entry")}</option>
          {#if !destination && button.kind !== "entry"}
            <option disabled value={button.kind + ":" + button.key}>{$ui("Destination unavailable")}</option>
          {/if}
          {#each choices as group}
            {#if group.options.length}
              <optgroup label={group.label}>
                {#each group.options as option}
                  <option value={group.kind + ":" + option.key}>{option.name}</option>
                {/each}
              </optgroup>
            {/if}
          {/each}
        </select>
      </label>
      {#if button.kind === "entry"}
        {@const workspace = choices.find((group) => group.kind === "workspace")?.options[0]}
        <div class="group">
          <h3>{$ui("Find an entry")}</h3>
          <AsyncEntityPicker
            {search}
            dropdown={false}
            emptyLibraryMessage={$ui("No entries yet.")}
            emptyMessage={$ui("No matching entries.")}
            placeholder={$ui("Find an entry")}
            ariaLabel={$ui("Find an entry")}
            resultsSectionLabel={$ui("Entries")}
            selectedIds={button.key ? [button.key] : []}
            onSelect={(entry) => (button.key = entry.id)} />
          {#if workspace && !button.key}
            <button type="button" onclick={() => (button = { kind: "workspace", key: workspace.key })}>
              {$ui("Use {0} instead", workspace.name)}
            </button>
          {/if}
          {#if destination}<p>{destination.name} · {destination.description}</p>{/if}
        </div>
      {/if}
      {#if destination}
        <label class="group"
          >{$ui("Button label")}
          <input type="text" class="control-field" placeholder={destination.label} bind:value={button.label} />
        </label>
        <HomeIconPicker label={$ui("Button icon")} bind:value={button.icon} />
      {:else if button.key}
        <p role="status">{$ui("Destination unavailable. Choose another destination or remove this button.")}</p>
      {/if}
    {:else if view === "choose" && section.kind === "templates"}
      {@const items = section.items}
      <label
        >{$ui("Find a template")}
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
              <input
                type="checkbox"
                class="choice-input"
                checked={items.some((entry) => entry.kind === option.kind && entry.key === option.key)}
                onchange={() => toggle(items, option)} />
            </label>
          {/each}
        </div>
      {:else}
        <p role="status">{$ui("No matching templates.")}</p>
        {#if query}<button type="button" onclick={() => (query = "")}>{$ui("Clear search")}</button>{/if}
      {/each}
    {:else if view === "section"}
      <label
        >{$ui("Section title")}
        <input
          class="control-field"
          type="text"
          placeholder={heading({ ...section, title: "" })}
          bind:value={section.title} />
      </label>
      {#if section.kind === "note"}
        <label class="group"
          >{$ui("Note")}
          <textarea rows="7" bind:value={section.text}></textarea>
        </label>
        <p>{$ui("This note stays on this device. Project backups and snapshots don’t include it.")}</p>
      {:else if section.kind === "templates" || section.kind === "buttons"}
        {@const items = section.items}
        <div class="line group">
          {#if section.kind === "templates"}
            <h3>{$ui("Quick access templates")}</h3>
            <button type="button" onclick={() => show("choose")}><Plus size={14} /> {$ui("Choose templates")}</button>
          {:else}
            <h3>{$ui("Buttons")}</h3>
            <button type="button" onclick={() => editButton()}><Plus size={14} /> {$ui("Add button")}</button>
          {/if}
        </div>
        <div class="list">
          {#if !items.length && section.kind === "buttons"}<p role="status">{sectionHint(section)}</p>{/if}
          {#each items as entry, index (entry)}
            {@const target = resolve(entry)}
            <OrderRow {items} {index} label={name(entry)}>
              <button
                type="button"
                class="edit"
                onclick={() => (section.kind === "buttons" ? editButton(entry) : shortcut(entry))}>
                {@render glyph(entry, target)}
                <span
                  ><strong>{name(entry)}</strong>
                  <small
                    >{target
                      ? section.kind === "buttons"
                        ? target.label
                        : $ui("Edit label or icon")
                      : section.kind === "buttons"
                        ? $ui("Change destination")
                        : $ui("Choose templates")}</small>
                </span>
              </button>
              {#snippet action()}{@render remove(items, index)}{/snippet}
            </OrderRow>
          {/each}
        </div>
      {/if}
      <HomeIconPicker label={$ui("Heading icon")} bind:value={section.icon} />
      {#if section.id !== "start" && (section.kind === "note" || section.kind === "templates" || section.kind === "buttons")}
        <button class="group" type="button" onclick={removeWidget}><Trash2 size={15} /> {$ui("Remove widget")}</button>
      {/if}
    {:else if view === "shortcut" && item}
      {@const target = resolve(item)}
      <label
        >{$ui("Shortcut label")}
        <input class="control-field" type="text" placeholder={$ui("Use template name")} bind:value={item.label} />
      </label>
      {#if !target}
        <p>{$ui("Destination unavailable")}</p>
        <button type="button" onclick={() => show("choose")}>{$ui("Choose templates")}</button>
      {/if}
      <HomeIconPicker label={$ui("Shortcut icon")} bind:value={item.icon} />
    {/if}
  </div>
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}
  <footer>
    {#if view === "layout"}
      <button
        type="button"
        class="reset"
        onclick={() =>
          (draft = resetHome(
            draft,
            creation.shortcuts.map((s) => s.key),
          ))}>
        <RotateCcw size={14} />
        {$ui("Reset layout")}
      </button>
      <button type="button" class="quiet-button" onclick={cancel}>{$ui("Cancel")}</button>
      <button type="button" class="primary-button" onclick={save}>{failure ? $ui("Retry") : $ui("Save layout")}</button>
    {:else if view === "button"}
      <button type="button" class="reset" onclick={back}>{$ui("Cancel")}</button>
      <button type="button" class="primary-button" disabled={!destination} onclick={applyButton}>{$ui("Apply")}</button>
    {:else if view === "remove"}
      <button type="button" class="quiet-button" onclick={back}>{$ui("Keep note")}</button>
      <button type="button" class="danger-button" onclick={removeWidget}>{$ui("Remove note")}</button>
    {:else if view === "widgets"}
      <button type="button" class="quiet-button" onclick={back}>{$ui("Back to layout")}</button>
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
header,
.content,
footer {
  padding: 18px 22px;
}
header,
.master {
  border-bottom: 1px solid var(--line);
}
.master {
  padding-bottom: 16px;
}
.content {
  overflow: auto;
  flex: 1;
}
.line,
footer,
.choice,
button:not(.primary-button, .quiet-button, .danger-button) {
  display: flex;
  align-items: center;
  gap: 8px;
}
.line {
  justify-content: space-between;
}
footer {
  border-top: 1px solid var(--line);
  padding: 14px 18px;
  flex-wrap: wrap;
  justify-content: flex-end;
}
.reset,
footer > span {
  margin-inline-end: auto;
}
h2,
h3,
p {
  margin: 0;
}
h2 {
  font: var(--type-section);
  font-size: 1.4375rem;
  flex: 1;
  letter-spacing: -0.025em;
}
h3 {
  font: var(--type-row);
  font-weight: 650;
}
p,
footer > span {
  color: var(--secondary-ink);
  font-weight: 400;
}
p {
  margin-top: 5px;
}
.failure {
  color: var(--danger);
  padding: 8px 20px;
}
.group {
  margin-top: 18px;
}
.list {
  border-top: 1px solid var(--line);
  margin-top: 8px;
}
button:not(.primary-button, .quiet-button, .danger-button) {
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
button:enabled:hover:not(.primary-button, .quiet-button, .danger-button) {
  background: var(--selection-bg);
}
button.icon {
  width: 28px;
  justify-content: center;
  color: var(--secondary-ink);
}
button.edit {
  flex: 1;
  padding-block: 6px;
  min-width: 0;
}
.edit strong {
  color: var(--ink);
  font-weight: 600;
}
.edit.muted,
.muted strong {
  color: var(--secondary-ink);
}
small {
  display: block;
  margin-top: 2px;
  font: var(--type-secondary);
  font-weight: 500;
}
.home-editor :global(svg) {
  flex: none;
}
button.switch {
  padding-inline-start: 6px;
}
.switch span {
  width: 34px;
  padding: 3px;
  background: var(--control-border);
  border-radius: 16px;
  box-sizing: border-box;
}
.switch span::before {
  display: block;
  content: "";
  width: 14px;
  height: 14px;
  background: var(--surface);
  border-radius: 50%;
}
.switch[aria-checked="true"] span {
  background: var(--action-bg);
}
.switch[aria-checked="true"] span::before {
  margin-inline-start: auto;
  background: var(--action-ink);
}
.switch:disabled {
  opacity: 0.45;
  cursor: default;
}
label {
  font-weight: 600;
}
label.group {
  display: block;
}
textarea {
  margin-top: 6px;
}
.note-copy {
  white-space: pre-wrap;
}
button.widget {
  width: 100%;
  padding: 16px 0;
  border-bottom: 1px solid var(--line);
}
.widget span {
  flex: 1;
  color: var(--ink);
}
.widget small {
  color: var(--secondary-ink);
}
input.control-field,
select.control-field {
  margin-top: 7px;
  background: var(--surface);
}
.simple,
.choice {
  min-height: 41px;
  border-bottom: 1px solid var(--line);
}
.choice {
  cursor: pointer;
  font-weight: 500;
}
.choice span {
  flex: 1;
}
@media (pointer: coarse) {
  button.icon {
    width: 44px;
  }
}
@container workbench (max-width: 440px) {
  header,
  .content,
  footer {
    padding: 10px 12px;
  }
}
</style>
