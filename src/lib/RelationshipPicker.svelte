<script lang="ts">
import { schemaLabels } from "$lib/i18n/manifest-copy";
import { ui } from "$lib/i18n/ui";
import { tick, type Snippet } from "svelte";
import { Plus, X } from "@lucide/svelte";
import type { FieldDefinition } from "../../packages/module-api/src/index";
import AsyncEntityPicker from "./entity-lifecycle/AsyncEntityPicker.svelte";
import {
  type AsyncEntityOption,
  type AsyncEntityResolveFn,
  type AsyncEntitySearchFn,
  type AsyncEntitySearchQuery,
} from "./entity-lifecycle/asyncEntityQuery.ts";

let {
  field,
  label = field.label,
  selectedIds,
  onChange,
  search,
  resolveSelected,
  placeholder = $ui("Search and select entities…"),
  hideChips = false,
  onCreate,
  pageSize = 20,
  links,
  blocked = false,
}: {
  field: FieldDefinition;
  label?: string;
  selectedIds: string[];
  onChange: (ids: string[]) => unknown;
  /** Backend-paged search. Must not rely on a full in-memory entity list. */
  search: AsyncEntitySearchFn;
  /** Resolve chip labels for selected IDs (exact reads / small cache). */
  resolveSelected?: AsyncEntityResolveFn;
  placeholder?: string;
  hideChips?: boolean;
  onCreate?: (name: string) => Promise<string | null>;
  pageSize?: number;
  /** In the fields dialog keep the existing links visible and reveal search on request. */
  links?: Snippet<[boolean]>;
  blocked?: boolean;
} = $props();

let expanded = $state(false);
let saving = $state(false);
let failed = $state(false);
let trigger = $state<HTMLButtonElement>();
let picker = $state<HTMLDivElement>();
const action = $derived.by(() => {
  if (isOne() && selectedIds.length) return $ui("Change {0}", label);
  if (field.relationshipType === "occurred_at") return $ui("Add location");
  if (field.relationshipType === "involves") return $ui("Add participant");
  return $ui("Add {0}", label);
});

async function toggle() {
  expanded = !expanded;
  failed = false;
  await tick();
  if (expanded) picker?.querySelector("input")?.focus();
  else trigger?.focus();
}

async function commit(ids: string[]) {
  if (!links) return onChange(ids);
  if (saving || blocked) return;
  saving = true;
  failed = false;
  try {
    failed = !(await onChange(ids));
  } catch {
    failed = true;
  } finally {
    saving = false;
  }
  if (expanded && !failed) await toggle();
}

let creating = $state(false);
let selectedEntities = $state<AsyncEntityOption[]>([]);
let createQuery = $state("");

const entityTypes = $derived(field.targetEntityTypes?.length ? [...field.targetEntityTypes] : undefined);

const scopedSearch: AsyncEntitySearchFn = async (query: AsyncEntitySearchQuery) => {
  createQuery = query.text;
  return search({
    ...query,
    entityTypes: query.entityTypes ?? entityTypes,
    excludedEntityTypes: query.excludedEntityTypes,
    excludeIds: [...(query.excludeIds ?? []), ...selectedIds],
  });
};

function isOne() {
  return (field as { cardinality?: string }).cardinality === "one";
}

function add(entity: AsyncEntityOption) {
  if (selectedIds.includes(entity.id) || saving) return;
  if (isOne()) {
    void commit([entity.id]);
    return;
  }
  const next = new Set(selectedIds);
  next.add(entity.id);
  void commit([...next]);
}

function remove(id: string) {
  onChange(selectedIds.filter((selectedId) => selectedId !== id));
}

function entityFor(id: string) {
  return selectedEntities.find((entity) => entity.id === id);
}

const canCreate = $derived(
  Boolean(onCreate) &&
    createQuery.trim().length > 0 &&
    !creating &&
    !selectedEntities.some((entity) => entity.name.toLowerCase() === createQuery.trim().toLowerCase()),
);

async function createNamed() {
  if (!onCreate || !canCreate) return;
  creating = true;
  try {
    const id = await onCreate(createQuery.trim());
    if (id) {
      await commit(isOne() ? [id] : [...new Set([...selectedIds, id])]);
    }
  } finally {
    creating = false;
  }
}

$effect(() => {
  const ids = [...selectedIds];
  let cancelled = false;
  void (async () => {
    if (ids.length === 0) {
      if (!cancelled) selectedEntities = [];
      return;
    }
    if (resolveSelected) {
      const resolved = await resolveSelected(ids);
      if (!cancelled) {
        selectedEntities = ids.map(
          (id) => resolved.find((entity) => entity.id === id) ?? { id, name: id, entityType: null },
        );
      }
      return;
    }
    if (!cancelled) {
      selectedEntities = ids.map((id) => ({ id, name: id, entityType: null }));
    }
  })();
  return () => {
    cancelled = true;
  };
});
</script>

<div class="relationship-picker">
  {#if selectedIds.length > 0 && !hideChips}
    <div class="relationship-selection" aria-label={$ui("Selected {0}", label)}>
      {#each selectedIds as id}
        {@const entity = entityFor(id)}
        <button
          type="button"
          class="relationship-chip"
          data-entity-id={id}
          onclick={() => remove(id)}
          title={$ui("Remove {0}", entity?.name ?? id)}>
          <span>{entity?.name ?? id}</span><b aria-hidden="true"><X size={12} strokeWidth={1.8} /></b>
        </button>
      {/each}
    </div>
  {/if}
  {#if links}
    <div class="link-heading">
      <h3>{label}</h3>
      <button
        type="button"
        aria-expanded={expanded}
        bind:this={trigger}
        disabled={blocked || creating || saving}
        onclick={toggle}>
        {#if expanded}{$ui("Cancel")}{:else}<Plus size={16} aria-hidden="true" />{action}{/if}
      </button>
    </div>
    {@render links(saving || creating || blocked)}
    {#if saving}<span role="status">{$ui("Saving…")}</span>{/if}
    {#if failed}<span role="alert">{$ui("Could not save this link. Check the entry and try again.")}</span>{/if}
  {/if}
  {#if !links || expanded}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Escape bubbles from search and paging controls) -->
    <div
      bind:this={picker}
      role="group"
      aria-label={label}
      onkeydown={(event) => {
        if (links && event.key === "Escape" && !event.isComposing) {
          event.preventDefault();
          event.stopPropagation();
          if (!saving && !creating) void toggle();
        }
      }}>
      <AsyncEntityPicker
        dropdown={!links}
        disabled={saving || blocked || creating}
        search={scopedSearch}
        {entityTypes}
        {selectedIds}
        {pageSize}
        {placeholder}
        ariaLabel={label}
        emptyLibraryMessage={entityTypes?.length === 1
          ? $ui("No entries of type “{0}” yet.", $schemaLabels.type(entityTypes[0]))
          : $ui("No eligible entries yet.")}
        emptyMessage={$ui("No matching entries.")}
        excludeIds={selectedIds}
        onSelect={add} />
      {#if canCreate}
        <button type="button" class="relationship-create" onclick={() => void createNamed()}
          >{creating ? $ui("Creating…") : $ui("Create “{0}”", createQuery.trim())}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
.relationship-picker {
  position: relative;
  display: grid;
  gap: 6px;
}
.link-heading,
.link-heading button {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
}
.link-heading {
  justify-content: space-between;
}
.link-heading h3 {
  margin: 0;
  font: var(--type-row);
  color: var(--ink);
  overflow-wrap: anywhere;
}
.link-heading button {
  padding: 0;
  border: none;
  background: transparent;
  color: var(--link-ink);
  min-height: var(--control-min-height);
  font: var(--type-control);
  cursor: pointer;
}
.link-heading button:enabled:hover {
  text-decoration: underline;
}
.link-heading button:disabled {
  color: var(--unavailable-ink);
}
[role="alert"] {
  color: var(--danger);
}
.relationship-selection {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.relationship-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  width: auto;
  margin: 0;
  padding: 5px 7px;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface-muted);
  color: var(--ink-soft);
  font-size: 10px;
  cursor: pointer;
}
.relationship-chip:hover {
  border-color: var(--accent-soft);
  color: var(--ink);
}
.relationship-chip b {
  color: var(--accent);
  font-size: 13px;
  line-height: 1;
}
.relationship-create {
  width: 100%;
  min-height: var(--touch-target-min, 44px);
  padding: 8px 10px;
  border: 1px dashed var(--line-strong);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink-soft);
  text-align: left;
  cursor: pointer;
  font-size: 11px;
}
.relationship-create:hover {
  border-color: var(--accent);
  color: var(--ink);
}
</style>
