<script lang="ts">
import { nativeErrorText } from "$lib/i18n/native-errors.ts";
import { ui } from "$lib/i18n/ui";
import type { EntitySummary, ModuleContext } from "../../../packages/module-api/src/index";
import type { Snippet } from "svelte";
import { Castle, ChevronRight, Plus, Search, UserPlus } from "@lucide/svelte";
import { ENTITY_ACTIONS } from "$lib/entity-lifecycle/vocabulary.ts";
import { toAsyncEntityPage } from "$lib/entity-lifecycle/asyncEntityQuery.ts";
import { PERSON_TYPE } from "./model.ts";
import { houseMemberSummaries, listHouses, formatHouseMemberSummary } from "./fetch.ts";
import type { HouseMemberSummary } from "./model.ts";

let {
  context,
  avatar,
  onSelect,
  onSelectHouse,
  onNewPerson,
  onNewHouse,
}: {
  context: ModuleContext;
  avatar?: Snippet<[string, string]>;
  onSelect: (person: EntitySummary) => void;
  onSelectHouse: (house: { id: string; name: string }) => void;
  onNewPerson?: () => void;
  onNewHouse?: () => void;
} = $props();

const pageSize = 20;
let peopleQuery = $state("");
let people = $state<EntitySummary[]>([]);
let peopleTotal = $state(0);
let peopleOffset = $state(0);
let peopleBusy = $state(false);
let peopleError = $state("");
let peopleToken = 0;
let housesQuery = $state("");
let houses = $state<{ id: string; name: string }[]>([]);
let houseSummaries = $state(new Map<string, HouseMemberSummary>());
let housesBusy = $state(false);
let housesError = $state("");
let housesTotal = $state(0);
let housesOffset = $state(0);
let housesToken = 0;

const emptyPeople = $derived(!peopleBusy && people.length === 0 && !peopleQuery.trim() && peopleTotal === 0);
const emptyHouses = $derived(!housesBusy && houses.length === 0 && !housesQuery.trim() && housesTotal === 0);
let peopleActiveIndex = $state(-1);
let housesActiveIndex = $state(-1);
const peopleListId = "landing-people-listbox";
const housesListId = "landing-houses-listbox";

$effect(() => {
  void people;
  peopleActiveIndex = people.length > 0 ? 0 : -1;
});

$effect(() => {
  void houses;
  housesActiveIndex = houses.length > 0 ? 0 : -1;
});

function onPeopleSearchKeydown(event: KeyboardEvent) {
  if (people.length === 0) return;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    peopleActiveIndex = (peopleActiveIndex + 1) % people.length;
    return;
  }
  if (event.key === "ArrowUp") {
    event.preventDefault();
    peopleActiveIndex = (peopleActiveIndex - 1 + people.length) % people.length;
    return;
  }
  if (event.key === "Enter" && peopleActiveIndex >= 0 && people[peopleActiveIndex]) {
    event.preventDefault();
    pickPerson(people[peopleActiveIndex]);
  }
}

function onHousesSearchKeydown(event: KeyboardEvent) {
  if (houses.length === 0) return;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    housesActiveIndex = (housesActiveIndex + 1) % houses.length;
    return;
  }
  if (event.key === "ArrowUp") {
    event.preventDefault();
    housesActiveIndex = (housesActiveIndex - 1 + houses.length) % houses.length;
    return;
  }
  if (event.key === "Enter" && housesActiveIndex >= 0 && houses[housesActiveIndex]) {
    event.preventDefault();
    onSelectHouse(houses[housesActiveIndex]);
  }
}

async function searchPeople(nextOffset = 0) {
  const request = ++peopleToken;
  peopleBusy = true;
  peopleError = "";
  try {
    const page = await context.entities.query({
      types: [PERSON_TYPE],
      text: peopleQuery.trim() || undefined,
      sortField: "name",
      sortDirection: "asc",
      offset: nextOffset,
      limit: pageSize,
    });
    if (request !== peopleToken) return;
    const normalized = toAsyncEntityPage(page);
    people = normalized.items.map((item) => ({
      id: item.id as EntitySummary["id"],
      name: item.name,
      type: item.entityType ?? PERSON_TYPE,
      deleted: false,
      revision: item.revision ?? "",
    }));
    peopleTotal = normalized.total;
    peopleOffset = normalized.offset;
  } catch (cause) {
    if (request !== peopleToken) return;
    peopleError = cause instanceof Error ? cause.message : String(cause);
    people = [];
  } finally {
    if (request === peopleToken) peopleBusy = false;
  }
}

async function loadHouses(nextOffset = 0) {
  const request = ++housesToken;
  housesBusy = true;
  housesError = "";
  try {
    const page = await listHouses(context, {
      text: housesQuery.trim() || undefined,
      offset: nextOffset,
      limit: pageSize,
    });
    if (request !== housesToken) return;
    houses = page.items;
    housesTotal = page.total;
    housesOffset = page.offset;
    houseSummaries = await houseMemberSummaries(
      context,
      page.items.map((house) => house.id),
    );
    if (request !== housesToken) return;
  } catch (cause) {
    if (request !== housesToken) return;
    housesError = cause instanceof Error ? cause.message : String(cause);
    houses = [];
    housesTotal = 0;
    houseSummaries = new Map();
  } finally {
    if (request === housesToken) housesBusy = false;
  }
}

function pickPerson(person: { id: string; name: string; revision?: string | null }) {
  onSelect({
    id: person.id as EntitySummary["id"],
    name: person.name,
    type: PERSON_TYPE,
    deleted: false,
    revision: person.revision ?? "",
  });
}

$effect(() => {
  peopleQuery;
  void searchPeople(0);
});

$effect(() => {
  housesQuery;
  void loadHouses(0);
});
</script>

<section class="landing">
  <header class="landing-copy">
    <div>
      <span class="overline">{$ui("TREE")}</span>
      <h1>{$ui("Choose a root")}</h1>
      <p>{$ui("Choose a person to see their relatives or a house to see its members.")}</p>
    </div>
    <div class="landing-create" role="group" aria-label={$ui("Create")}>
      <button type="button" class="primary-button" onclick={() => (onNewPerson ? onNewPerson() : undefined)}
        ><UserPlus size={14} strokeWidth={1.8} aria-hidden="true" /> {ENTITY_ACTIONS.newPerson}</button>
      <button type="button" class="quiet-button" onclick={() => (onNewHouse ? onNewHouse() : undefined)}
        ><Plus size={14} strokeWidth={1.8} aria-hidden="true" /> {ENTITY_ACTIONS.newHouse}</button>
    </div>
  </header>

  <div class="columns">
    <section class="panel" aria-labelledby="landing-people-title">
      <div class="panel-heading">
        <div>
          <span class="panel-kicker">{$ui("PEOPLE")}</span>
          <strong id="landing-people-title"
            >{peopleTotal === 1 ? $ui("{0} person", 1) : $ui("{0} people", peopleTotal)}</strong>
        </div>
      </div>
      {#if peopleTotal || peopleQuery || peopleError}
        <label class="search-field">
          <span class="input-wrap">
            <span class="input-icon" aria-hidden="true"><Search size={14} strokeWidth={1.8} /></span>
            <input
              type="search"
              bind:value={peopleQuery}
              placeholder={$ui("Search people")}
              role="combobox"
              aria-expanded="true"
              aria-autocomplete="list"
              aria-controls={peopleListId}
              aria-activedescendant={peopleActiveIndex >= 0 ? `${peopleListId}-option-${peopleActiveIndex}` : undefined}
              aria-label={$ui("Search people")}
              onkeydown={onPeopleSearchKeydown} />
          </span>
        </label>
      {/if}
      <div class="panel-list" id={peopleListId} role="listbox" aria-label={$ui("People")}>
        {#if peopleError}<p class="error" role="alert">{$nativeErrorText(peopleError)}</p>{/if}
        {#if peopleBusy && people.length === 0}<p class="hint">{$ui("Loading people…")}</p>
        {:else if emptyPeople}
          <p class="hint">
            {$ui("No people yet. Use {0} above — they also appear in Lore.", ENTITY_ACTIONS.newPerson)}
          </p>
        {:else if people.length === 0}<p class="hint">{$ui("No people match this search.")}</p>
        {:else}
          {#each people as person, index (person.id)}
            <button
              type="button"
              id={`${peopleListId}-option-${index}`}
              role="option"
              aria-selected={index === peopleActiveIndex}
              class="collection-item"
              class:active={index === peopleActiveIndex}
              onmousemove={() => (peopleActiveIndex = index)}
              onclick={() => pickPerson(person)}>
              {#if avatar}
                <span class="item-glyph">{@render avatar(person.id, person.name)}</span>
              {:else}
                <span class="item-glyph fallback" aria-hidden="true">{person.name.slice(0, 1)}</span>
              {/if}
              <span class="item-copy"><strong>{person.name}</strong><small>{$ui("Person")}</small></span>
              <span class="item-arrow" aria-hidden="true"><ChevronRight size={16} strokeWidth={1.8} /></span>
            </button>
          {/each}
        {/if}
      </div>
      {#if peopleTotal > people.length}
        <div class="pager">
          <button
            type="button"
            class="quiet-button"
            disabled={peopleOffset === 0}
            onclick={() => void searchPeople(Math.max(0, peopleOffset - pageSize))}>{$ui("Previous")}</button>
          <button
            type="button"
            class="quiet-button"
            disabled={peopleOffset + people.length >= peopleTotal}
            onclick={() => void searchPeople(peopleOffset + pageSize)}>{$ui("Next")}</button>
        </div>
      {/if}
    </section>

    <section class="panel" aria-labelledby="landing-houses-title">
      <div class="panel-heading">
        <div>
          <span class="panel-kicker">{$ui("HOUSES")}</span>
          <strong id="landing-houses-title"
            >{housesTotal === 1 ? $ui("{0} house", 1) : $ui("{0} houses", housesTotal)}</strong>
        </div>
      </div>
      {#if housesTotal || housesQuery || housesError}
        <label class="search-field">
          <span class="input-wrap">
            <span class="input-icon" aria-hidden="true"><Search size={14} strokeWidth={1.8} /></span>
            <input
              type="search"
              bind:value={housesQuery}
              placeholder={$ui("Search houses")}
              role="combobox"
              aria-expanded="true"
              aria-autocomplete="list"
              aria-controls={housesListId}
              aria-activedescendant={housesActiveIndex >= 0 ? `${housesListId}-option-${housesActiveIndex}` : undefined}
              aria-label={$ui("Search houses")}
              onkeydown={onHousesSearchKeydown} />
          </span>
        </label>
      {/if}
      <div class="panel-list" id={housesListId} role="listbox" aria-label={$ui("Houses")}>
        {#if housesError}<p class="error" role="alert">{$nativeErrorText(housesError)}</p>{/if}
        {#if housesBusy && houses.length === 0}
          <p class="hint">{$ui("Loading houses…")}</p>
        {:else if emptyHouses}
          <p class="hint">{$ui("No houses yet. Use {0} above to start a lineage.", ENTITY_ACTIONS.newHouse)}</p>
        {:else if houses.length === 0}
          <p class="hint">{$ui("No houses match this search.")}</p>
        {:else}
          {#each houses as house, index (house.id)}
            {@const summary = houseSummaries.get(house.id)}
            <button
              type="button"
              id={`${housesListId}-option-${index}`}
              role="option"
              aria-selected={index === housesActiveIndex}
              class="collection-item"
              class:active={index === housesActiveIndex}
              onmousemove={() => (housesActiveIndex = index)}
              onclick={() => onSelectHouse(house)}>
              <span class="item-glyph house" aria-hidden="true"><Castle size={16} strokeWidth={1.8} /></span>
              <span class="item-copy"
                ><strong>{house.name}</strong><small
                  >{formatHouseMemberSummary(summary, { pending: housesBusy && !summary })}</small
                ></span>
              <span class="item-arrow" aria-hidden="true"><ChevronRight size={16} strokeWidth={1.8} /></span>
            </button>
          {/each}
        {/if}
      </div>
      {#if housesTotal > houses.length}
        <div class="pager">
          <button
            type="button"
            class="quiet-button"
            disabled={housesOffset === 0}
            onclick={() => void loadHouses(Math.max(0, housesOffset - pageSize))}>{$ui("Previous")}</button>
          <button
            type="button"
            class="quiet-button"
            disabled={housesOffset + houses.length >= housesTotal}
            onclick={() => void loadHouses(housesOffset + pageSize)}>{$ui("Next")}</button>
        </div>
      {/if}
    </section>
  </div>
</section>

<style>
.landing {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  gap: 18px;
  padding: 22px 24px 24px;
}
.landing-copy {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}
.landing-create {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.landing-copy h1 {
  margin: 4px 0 0;
  color: var(--ink);
  font: 500 28px/1.15 var(--font-display, "Iowan Old Style", Palatino, serif);
}
.landing-copy p {
  max-width: 52ch;
  margin: 6px 0 0;
  color: var(--ink-muted);
  font-size: 12px;
  line-height: 1.5;
}
.overline,
.panel-kicker {
  display: block;
  color: var(--accent);
  font-size: 9px;
  font-weight: 800;
  letter-spacing: 0.12em;
}
.columns {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
  min-height: 0;
  flex: 1 1 auto;
}
.panel {
  display: flex;
  min-width: 0;
  min-height: 0;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--surface);
  box-shadow: var(--shadow-sm);
}
.panel-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 16px 16px 10px;
}
.panel-heading strong {
  display: block;
  margin-top: 4px;
  font: 500 22px var(--font-display, "Iowan Old Style", Palatino, serif);
}
.search-field {
  padding: 0 12px 8px;
}
.input-wrap {
  position: relative;
  display: flex;
  align-items: center;
}
.input-icon {
  position: absolute;
  left: 9px;
  display: grid;
  place-items: center;
  color: var(--ink-muted);
  pointer-events: none;
}
.input-wrap input {
  width: 100%;
  box-sizing: border-box;
  min-height: 34px;
  padding: 7px 10px 7px 32px;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  background: var(--surface);
  color: var(--ink);
  font-size: 13px;
}
.panel-list {
  display: grid;
  gap: 8px;
  min-height: 0;
  flex: 1 1 auto;
  align-content: start;
  overflow: auto;
  padding: 4px 12px 12px;
}
.collection-item {
  display: flex;
  align-items: center;
  gap: 9px;
  width: 100%;
  min-height: 58px;
  margin: 0;
  padding: 9px 10px;
  overflow: hidden;
  border: 1px solid var(--theme-warning-border, #ebe7de);
  border-radius: 9px;
  background: var(--surface);
  color: var(--ink);
  font: inherit;
  line-height: 1.2;
  text-align: left;
  cursor: pointer;
}
.collection-item:hover,
.collection-item.active {
  border-color: var(--theme-warning-border, #e5d8c6);
  box-shadow: var(--shadow-sm);
}
.collection-item.active {
  border-color: var(--accent-soft, var(--accent));
}
.collection-item:focus-visible {
  outline: 3px solid rgba(180, 119, 63, 0.25);
  outline-offset: 1px;
}
.item-glyph {
  display: grid;
  width: 40px;
  height: 40px;
  flex: 0 0 40px;
  place-items: center;
  overflow: hidden;
  border-radius: 10px;
}
.item-glyph.fallback,
.item-glyph.house {
  background: var(--theme-warning-bg, #f4f0e8);
  color: var(--accent-dark, var(--accent));
  font-size: 14px;
  font-weight: 700;
}
.item-copy {
  display: grid;
  min-width: 0;
  align-content: center;
  gap: 4px;
  overflow: hidden;
}
.item-copy strong {
  overflow: hidden;
  font-size: 13px;
  font-weight: 700;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.item-copy small {
  width: max-content;
  max-width: 220px;
  padding: 3px 6px;
  border-radius: 4px;
  background: var(--theme-warning-bg, #f4f0e8);
  color: var(--ink-faint);
  font-size: 10px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.item-arrow {
  flex: 0 0 10px;
  margin-left: auto;
  color: var(--theme-warning-text, #c3b6a4);
}
.collection-item:hover .item-arrow {
  color: var(--accent);
}
.hint,
.error {
  margin: 0;
  color: var(--ink-muted);
  font-size: 12px;
  line-height: 1.45;
}
.error {
  padding: 6px 8px;
  border: 1px solid var(--danger-line, #edcec5);
  border-radius: 8px;
  background: var(--danger-bg, #fff2ee);
  color: var(--theme-danger-text, #8a2b2b);
}
.pager {
  display: flex;
  gap: 8px;
  padding: 8px 12px 12px;
  border-top: 1px solid var(--line);
}
.quiet-button,
.primary-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 34px;
  padding: 0 12px;
  border-radius: 8px;
  font-size: 12px;
  cursor: pointer;
}
.quiet-button {
  border: 1px solid var(--line);
  background: var(--surface);
  color: var(--ink-soft, var(--ink));
}
.primary-button {
  border: 1px solid transparent;
  background: var(--accent-dark, var(--accent));
  color: #fff;
  font-weight: 600;
}
.quiet-button:disabled,
.primary-button:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
@media (max-width: 900px) {
  .columns {
    grid-template-columns: 1fr;
  }
  .landing {
    height: auto;
    overflow: auto;
  }
}
</style>
